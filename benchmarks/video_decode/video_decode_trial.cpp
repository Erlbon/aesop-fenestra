#define NOMINMAX
#include <windows.h>

#include <d3d11_4.h>
#include <dxgi1_4.h>
#include <mfapi.h>
#include <mferror.h>
#include <mfidl.h>
#include <mftransform.h>
#include <pdh.h>
#include <pdhmsg.h>
#include <psapi.h>
#include <wrl/client.h>

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavutil/hwcontext.h>
#include <libavutil/hwcontext_d3d11va.h>
#include <libavutil/log.h>
}

#include <algorithm>
#include <array>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <functional>
#include <map>
#include <memory>
#include <string>
#include <thread>
#include <vector>

using Microsoft::WRL::ComPtr;
using Clock = std::chrono::steady_clock;

namespace {

constexpr int RING = 3;
constexpr int WARP_ADAPTER = -1;

[[noreturn]] void fail(const std::string &what, long code = 0) {
    std::fprintf(stderr, "failed: %s (0x%08lx)\n", what.c_str(), static_cast<unsigned long>(code));
    std::exit(1);
}

void check(HRESULT hr, const char *what) {
    if (FAILED(hr)) {
        fail(what, hr);
    }
}

struct Options {
    std::string decoder;
    std::string handover;
    std::string clip;
    int adapter = 0;
    int view_width = 2880;
    int view_height = 1800;
    double fps = 0;
    int loops = 1;
    bool hash = false;
    std::string dump;

    bool hevc() const { return clip.find("hevc") != std::string::npos; }
    bool ten_bit() const { return clip.find("hevc10") != std::string::npos; }
    int width() const { return clip.find("2160") != std::string::npos ? 3840 : 1920; }
    int height() const { return clip.find("2160") != std::string::npos ? 2160 : 1080; }
};

struct Frame {
    ComPtr<ID3D11Texture2D> texture;
    UINT slice = 0;
    std::array<const uint8_t *, 3> planes{};
    std::array<int, 3> strides{};
    bool interleaved = false;
};

using FrameSink = std::function<void(const Frame &)>;

struct Decoder {
    virtual ~Decoder() = default;
    virtual void decode(const uint8_t *data, size_t len, int64_t index, const FrameSink &sink) = 0;
    virtual void finish(const FrameSink &sink) = 0;
    virtual std::string description() const = 0;
};

struct Device {
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    std::string name;
};

Device create_device(int adapter_index) {
    Device out;
    ComPtr<IDXGIFactory1> factory;
    check(CreateDXGIFactory1(IID_PPV_ARGS(&factory)), "CreateDXGIFactory1");
    ComPtr<IDXGIAdapter1> adapter;
    const bool warp = adapter_index == WARP_ADAPTER;
    if (warp) {
        out.name = "WARP";
    } else {
        check(factory->EnumAdapters1(adapter_index, &adapter), "EnumAdapters1");
        DXGI_ADAPTER_DESC1 desc;
        adapter->GetDesc1(&desc);
        char name[128];
        WideCharToMultiByte(CP_UTF8, 0, desc.Description, -1, name, sizeof(name), nullptr, nullptr);
        out.name = name;
    }
    for (const UINT video : {UINT(D3D11_CREATE_DEVICE_VIDEO_SUPPORT), 0u}) {
        const HRESULT hr = D3D11CreateDevice(
            adapter.Get(), warp ? D3D_DRIVER_TYPE_WARP : D3D_DRIVER_TYPE_UNKNOWN, nullptr,
            video | D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, &out.device,
            nullptr, &out.context);
        if (SUCCEEDED(hr)) {
            break;
        }
        std::printf("note: device with video=%u on %s failed 0x%08lx\n", video, out.name.c_str(),
                    static_cast<unsigned long>(hr));
    }
    if (!out.device) {
        fail("no D3D11 device");
    }
    ComPtr<ID3D11Multithread> multithread;
    check(out.context.As(&multithread), "ID3D11Multithread");
    multithread->SetMultithreadProtected(TRUE);
    return out;
}

class FfmpegDecoder : public Decoder {
public:
    FfmpegDecoder(const Options &options, const Device *device) {
        const AVCodec *codec =
            avcodec_find_decoder(options.hevc() ? AV_CODEC_ID_HEVC : AV_CODEC_ID_H264);
        ctx_ = avcodec_alloc_context3(codec);
        packet_ = av_packet_alloc();
        frame_ = av_frame_alloc();
        ctx_->pkt_timebase = AVRational{1, 1000000};
        if (device) {
            ctx_->thread_count = 1;
            ctx_->extra_hw_frames = 8;
            ctx_->get_format = choose_format;
            AVBufferRef *ref = av_hwdevice_ctx_alloc(AV_HWDEVICE_TYPE_D3D11VA);
            auto *hw = reinterpret_cast<AVHWDeviceContext *>(ref->data);
            auto *d3d = static_cast<AVD3D11VADeviceContext *>(hw->hwctx);
            d3d->device = device->device.Get();
            d3d->device->AddRef();
            const int ret = av_hwdevice_ctx_init(ref);
            if (ret < 0) {
                std::printf("note: av_hwdevice_ctx_init failed %d, decoding in software\n", ret);
                av_buffer_unref(&ref);
            } else {
                ctx_->hw_device_ctx = ref;
            }
        } else {
            ctx_->thread_count = 8;
        }
        if (avcodec_open2(ctx_, codec, nullptr) < 0) {
            fail("avcodec_open2");
        }
    }

    ~FfmpegDecoder() override {
        av_frame_free(&frame_);
        av_packet_free(&packet_);
        avcodec_free_context(&ctx_);
    }

    void decode(const uint8_t *data, size_t len, int64_t index, const FrameSink &sink) override {
        if (av_new_packet(packet_, static_cast<int>(len)) < 0) {
            fail("av_new_packet");
        }
        std::memcpy(packet_->data, data, len);
        packet_->pts = index;
        const int ret = avcodec_send_packet(ctx_, packet_);
        av_packet_unref(packet_);
        if (ret < 0) {
            fail("avcodec_send_packet", ret);
        }
        receive(sink);
    }

    void finish(const FrameSink &sink) override {
        avcodec_send_packet(ctx_, nullptr);
        receive(sink);
        avcodec_flush_buffers(ctx_);
    }

    std::string description() const override {
        return used_chip_ ? "FFmpeg D3D11VA" : "FFmpeg software";
    }

private:
    static AVPixelFormat choose_format(AVCodecContext *, const AVPixelFormat *offered) {
        const AVPixelFormat *last = offered;
        for (; *offered != AV_PIX_FMT_NONE; ++offered) {
            if (*offered == AV_PIX_FMT_D3D11) {
                return *offered;
            }
            last = offered;
        }
        return *last;
    }

    void receive(const FrameSink &sink) {
        while (avcodec_receive_frame(ctx_, frame_) == 0) {
            Frame out;
            if (frame_->format == AV_PIX_FMT_D3D11) {
                used_chip_ = true;
                out.texture = reinterpret_cast<ID3D11Texture2D *>(frame_->data[0]);
                out.slice = static_cast<UINT>(reinterpret_cast<intptr_t>(frame_->data[1]));
            } else {
                for (int plane = 0; plane < 3; ++plane) {
                    out.planes[plane] = frame_->data[plane];
                    out.strides[plane] = frame_->linesize[plane];
                }
            }
            sink(out);
            av_frame_unref(frame_);
        }
    }

    AVCodecContext *ctx_ = nullptr;
    AVPacket *packet_ = nullptr;
    AVFrame *frame_ = nullptr;
    bool used_chip_ = false;
};

class WindowsDecoder : public Decoder {
public:
    WindowsDecoder(const Options &options, const Device *device) {
        check(MFStartup(MF_VERSION, MFSTARTUP_LITE), "MFStartup");
        const GUID subtype = options.hevc() ? MFVideoFormat_HEVC : MFVideoFormat_H264;
        MFT_REGISTER_TYPE_INFO input{MFMediaType_Video, subtype};
        IMFActivate **found = nullptr;
        UINT32 count = 0;
        check(MFTEnumEx(MFT_CATEGORY_VIDEO_DECODER,
                        MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_LOCALMFT |
                            MFT_ENUM_FLAG_SORTANDFILTER,
                        &input, nullptr, &found, &count),
              "MFTEnumEx");
        if (count == 0) {
            fail("Windows has no decoder for this format");
        }
        wchar_t friendly[128] = L"?";
        found[0]->GetString(MFT_FRIENDLY_NAME_Attribute, friendly, 128, nullptr);
        char name[256];
        WideCharToMultiByte(CP_UTF8, 0, friendly, -1, name, sizeof(name), nullptr, nullptr);
        name_ = name;
        check(found[0]->ActivateObject(IID_PPV_ARGS(&transform_)), "ActivateObject");
        for (UINT32 i = 0; i < count; ++i) {
            found[i]->Release();
        }
        CoTaskMemFree(found);

        if (device) {
            attach(*device);
        }
        ten_bit_ = options.ten_bit();
        ComPtr<IMFMediaType> type;
        check(MFCreateMediaType(&type), "MFCreateMediaType");
        type->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video);
        type->SetGUID(MF_MT_SUBTYPE, subtype);
        MFSetAttributeSize(type.Get(), MF_MT_FRAME_SIZE, options.width(), options.height());
        MFSetAttributeRatio(type.Get(), MF_MT_FRAME_RATE, 30, 1);
        HRESULT hr = transform_->SetInputType(0, type.Get(), 0);
        if (hr == MF_E_UNSUPPORTED_D3D_TYPE) {
            std::printf("note: chip refused the format, Windows decodes in software\n");
            check(transform_->ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, 0), "release manager");
            hr = transform_->SetInputType(0, type.Get(), 0);
        }
        check(hr, "SetInputType");
        choose_output();
        check(transform_->ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0), "begin");
        check(transform_->ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0), "start");
    }

    ~WindowsDecoder() override {
        transform_.Reset();
        manager_.Reset();
        MFShutdown();
    }

    void decode(const uint8_t *data, size_t len, int64_t index, const FrameSink &sink) override {
        ComPtr<IMFMediaBuffer> buffer;
        check(MFCreateMemoryBuffer(static_cast<DWORD>(len), &buffer), "MFCreateMemoryBuffer");
        BYTE *target = nullptr;
        check(buffer->Lock(&target, nullptr, nullptr), "Lock");
        std::memcpy(target, data, len);
        buffer->Unlock();
        buffer->SetCurrentLength(static_cast<DWORD>(len));
        ComPtr<IMFSample> sample;
        check(MFCreateSample(&sample), "MFCreateSample");
        sample->AddBuffer(buffer.Get());
        sample->SetSampleTime(index * 333333);
        sample->SetSampleDuration(333333);
        HRESULT hr = transform_->ProcessInput(0, sample.Get(), 0);
        if (hr == MF_E_NOTACCEPTING) {
            receive(sink);
            hr = transform_->ProcessInput(0, sample.Get(), 0);
        }
        check(hr, "ProcessInput");
        receive(sink);
    }

    void finish(const FrameSink &sink) override {
        check(transform_->ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0), "end");
        check(transform_->ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0), "drain");
        receive(sink);
        check(transform_->ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0), "restart");
    }

    std::string description() const override {
        return name_ + (used_chip_ ? " (chip)" : " (software)");
    }

private:
    void attach(const Device &device) {
        ComPtr<IMFAttributes> attributes;
        UINT32 aware = 0;
        if (SUCCEEDED(transform_->GetAttributes(&attributes))) {
            attributes->GetUINT32(MF_SA_D3D11_AWARE, &aware);
        }
        if (!aware) {
            std::printf("note: the Windows decoder is not D3D11 aware\n");
            return;
        }
        attributes->SetUINT32(MF_SA_MINIMUM_OUTPUT_SAMPLE_COUNT, 8);
        UINT token = 0;
        check(MFCreateDXGIDeviceManager(&token, &manager_), "MFCreateDXGIDeviceManager");
        check(manager_->ResetDevice(device.device.Get(), token), "ResetDevice");
        const HRESULT hr = transform_->ProcessMessage(
            MFT_MESSAGE_SET_D3D_MANAGER, reinterpret_cast<ULONG_PTR>(manager_.Get()));
        if (FAILED(hr)) {
            std::printf("note: SET_D3D_MANAGER failed 0x%08lx, Windows decodes in software\n",
                        static_cast<unsigned long>(hr));
        }
    }

    void choose_output() {
        const GUID wanted = ten_bit_ ? MFVideoFormat_P010 : MFVideoFormat_NV12;
        ComPtr<IMFMediaType> chosen;
        check(transform_->GetOutputAvailableType(0, 0, &chosen), "no output type");
        ComPtr<IMFMediaType> type;
        for (DWORD i = 0; SUCCEEDED(transform_->GetOutputAvailableType(0, i, &type)); ++i) {
            GUID subtype;
            type->GetGUID(MF_MT_SUBTYPE, &subtype);
            if (subtype == wanted) {
                chosen = type;
                break;
            }
        }
        check(transform_->SetOutputType(0, chosen.Get(), 0), "SetOutputType");
        UINT32 width = 0;
        MFGetAttributeSize(chosen.Get(), MF_MT_FRAME_SIZE, &width, &coded_height_);
    }

    void receive(const FrameSink &sink) {
        for (;;) {
            MFT_OUTPUT_STREAM_INFO info{};
            check(transform_->GetOutputStreamInfo(0, &info), "GetOutputStreamInfo");
            MFT_OUTPUT_DATA_BUFFER output{};
            ComPtr<IMFSample> own;
            if (!(info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES)) {
                ComPtr<IMFMediaBuffer> buffer;
                check(MFCreateSample(&own), "MFCreateSample");
                check(MFCreateMemoryBuffer(info.cbSize, &buffer), "MFCreateMemoryBuffer");
                own->AddBuffer(buffer.Get());
                output.pSample = own.Get();
            }
            DWORD status = 0;
            const HRESULT hr = transform_->ProcessOutput(0, 1, &output, &status);
            ComPtr<IMFCollection> events;
            events.Attach(output.pEvents);
            if (hr == MF_E_TRANSFORM_NEED_MORE_INPUT) {
                return;
            }
            if (hr == MF_E_TRANSFORM_STREAM_CHANGE) {
                choose_output();
                continue;
            }
            check(hr, "ProcessOutput");
            ComPtr<IMFSample> sample;
            if (own) {
                sample = own;
            } else {
                sample.Attach(output.pSample);
            }
            emit(sample.Get(), sink);
        }
    }

    void emit(IMFSample *sample, const FrameSink &sink) {
        ComPtr<IMFMediaBuffer> buffer;
        check(sample->GetBufferByIndex(0, &buffer), "GetBufferByIndex");
        ComPtr<IMFDXGIBuffer> on_chip;
        Frame out;
        if (SUCCEEDED(buffer.As(&on_chip))) {
            used_chip_ = true;
            check(on_chip->GetResource(IID_PPV_ARGS(&out.texture)), "GetResource");
            check(on_chip->GetSubresourceIndex(&out.slice), "GetSubresourceIndex");
            sink(out);
            return;
        }
        BYTE *start = nullptr;
        LONG stride = 0;
        ComPtr<IMF2DBuffer> two_d;
        const bool is_two_d = SUCCEEDED(buffer.As(&two_d));
        if (is_two_d) {
            check(two_d->Lock2D(&start, &stride), "Lock2D");
        } else {
            check(buffer->Lock(&start, nullptr, nullptr), "Lock");
            ComPtr<IMFMediaType> type;
            check(transform_->GetOutputCurrentType(0, &type), "GetOutputCurrentType");
            UINT32 width = 0;
            MFGetAttributeSize(type.Get(), MF_MT_FRAME_SIZE, &width, &coded_height_);
            stride = static_cast<LONG>(width) * (ten_bit_ ? 2 : 1);
        }
        out.interleaved = true;
        out.planes = {start, start + static_cast<size_t>(stride) * coded_height_, nullptr};
        out.strides = {stride, stride, 0};
        sink(out);
        if (is_two_d) {
            two_d->Unlock2D();
        } else {
            buffer->Unlock();
        }
    }

    ComPtr<IMFTransform> transform_;
    ComPtr<IMFDXGIDeviceManager> manager_;
    std::string name_;
    UINT32 coded_height_ = 0;
    bool ten_bit_ = false;
    bool used_chip_ = false;
};

struct Hasher {
    uint64_t value = 0xcbf29ce484222325ull;

    void add(const void *data, size_t len) {
        const auto *bytes = static_cast<const uint8_t *>(data);
        for (; len >= 8; len -= 8, bytes += 8) {
            uint64_t word;
            std::memcpy(&word, bytes, 8);
            value = (value ^ word) * 0x100000001b3ull;
            value ^= value >> 29;
        }
        for (; len > 0; --len, ++bytes) {
            value = (value ^ *bytes) * 0x100000001b3ull;
        }
    }
};

struct SourceRect {
    int left, top, width, height;
};

SourceRect middle_with_shape_of_view(const Options &options) {
    const int64_t w = options.width(), h = options.height();
    const int64_t vw = options.view_width, vh = options.view_height;
    const int width = static_cast<int>(std::min(w, h * vw / vh)) & ~1;
    const int height = static_cast<int>(std::min(h, w * vh / vw)) & ~1;
    return {static_cast<int>((w - width) / 4 * 2), static_cast<int>((h - height) / 4 * 2), width,
            height};
}

template <typename T>
void convert_band(const Frame &frame, const SourceRect &rect, bool halved,
                  int first_row, int last_row, uint8_t *out) {
    const int extra = sizeof(T) == 2 ? 2 : 0;
    const int shift = 13 + extra, round = 1 << (shift - 1);
    const int luma_gain = 9539, red_v = 14686, green_u = 1747, green_v = 4366, blue_u = 17305;
    const int luma_offset = 16 << extra, chroma_offset = 128 << extra;
    const int step = halved ? 2 : 1;
    const int width = rect.width / step;
    const auto clamp = [](int v) { return static_cast<uint8_t>(std::clamp(v, 0, 255)); };
    const auto row_of = [&](int plane, int row) {
        return reinterpret_cast<const T *>(frame.planes[plane] +
                                           static_cast<ptrdiff_t>(row) * frame.strides[plane]);
    };
    for (int row = first_row; row < last_row; ++row) {
        const int source_row = rect.top + row * step;
        const T *luma = row_of(0, source_row) + rect.left;
        const T *below = halved ? row_of(0, source_row + 1) + rect.left : luma;
        const T *u_row = row_of(1, source_row / 2) + rect.left / 2;
        const T *v_row = row_of(2, source_row / 2) + rect.left / 2;
        uint8_t *pixel = out + static_cast<size_t>(row) * width * 4;
        for (int x = 0; x < width; ++x, pixel += 4) {
            const int at = halved ? x : x / 2;
            const int raw = halved ? (luma[2 * x] + luma[2 * x + 1] + below[2 * x] +
                                      below[2 * x + 1] + 2) / 4
                                   : luma[x];
            const int y = (raw - luma_offset) * luma_gain + round;
            const int u = u_row[at] - chroma_offset, v = v_row[at] - chroma_offset;
            pixel[0] = clamp((y + blue_u * u) >> shift);
            pixel[1] = clamp((y - green_u * u - green_v * v) >> shift);
            pixel[2] = clamp((y + red_v * v) >> shift);
            pixel[3] = 255;
        }
    }
}

class Handover {
public:
    Handover(const Options &options, Device device)
        : options_(options), device_(std::move(device)), rect_(middle_with_shape_of_view(options)) {}

    void take(const Frame &frame) {
        ++frames;
        if (!frame.texture) {
            take_from_memory(frame);
        } else if (options_.handover == "full") {
            copy_out(frame.texture.Get(), frame.slice, true);
        } else if (options_.handover == "small") {
            copy_out(draw(frame, 0), 0, false);
        } else if (options_.handover == "chip") {
            draw(frame, position_ % RING);
            wait_for_chip();
        }
    }

    void drain() {
        while (!pending_.empty()) {
            read_oldest();
        }
    }

    void save_picture(const std::string &path) const {
        FILE *file = std::fopen(path.c_str(), "wb");
        BITMAPFILEHEADER header{};
        BITMAPINFOHEADER info{};
        info.biSize = sizeof(info);
        info.biWidth = picture_width_;
        info.biHeight = -picture_height_;
        info.biPlanes = 1;
        info.biBitCount = 32;
        header.bfType = 0x4d42;
        header.bfOffBits = sizeof(header) + sizeof(info);
        header.bfSize = header.bfOffBits + static_cast<DWORD>(memory_.size());
        std::fwrite(&header, sizeof(header), 1, file);
        std::fwrite(&info, sizeof(info), 1, file);
        std::fwrite(memory_.data(), 1, memory_.size(), file);
        std::fclose(file);
    }

    int64_t frames = 0;
    Hasher hash;

private:
    struct Pending {
        ComPtr<ID3D11Texture2D> staging;
        bool video;
    };

    void take_from_memory(const Frame &frame) {
        const int bytes = options_.ten_bit() ? 2 : 1;
        if (options_.handover == "full" && options_.hash) {
            hash_planes(frame, bytes);
        }
        if (options_.handover != "small") {
            return;
        }
        if (frame.interleaved) {
            fail("the software Windows decoder is only measured with full or none");
        }
        const bool halved = rect_.width >= 2 * options_.view_width &&
                            rect_.height >= 2 * options_.view_height;
        picture_width_ = rect_.width / (halved ? 2 : 1);
        picture_height_ = rect_.height / (halved ? 2 : 1);
        memory_.resize(static_cast<size_t>(picture_width_) * picture_height_ * 4);
        constexpr int BANDS = 4;
        std::vector<std::thread> bands;
        for (int band = 0; band < BANDS; ++band) {
            const int first = picture_height_ * band / BANDS;
            const int last = picture_height_ * (band + 1) / BANDS;
            bands.emplace_back([&, first, last] {
                if (bytes == 2) {
                    convert_band<uint16_t>(frame, rect_, halved, first, last,
                                           memory_.data());
                } else {
                    convert_band<uint8_t>(frame, rect_, halved, first, last,
                                          memory_.data());
                }
            });
        }
        for (auto &band : bands) {
            band.join();
        }
    }

    void hash_planes(const Frame &frame, int bytes) {
        const int width = options_.width(), height = options_.height();
        std::vector<uint16_t> wide(width);
        std::vector<uint8_t> narrow(width);
        const auto add_row = [&](const uint8_t *row) {
            if (bytes == 2 && !frame.interleaved) {
                const auto *samples = reinterpret_cast<const uint16_t *>(row);
                for (int x = 0; x < width; ++x) {
                    wide[x] = static_cast<uint16_t>(samples[x] << 6);
                }
                hash.add(wide.data(), static_cast<size_t>(width) * 2);
            } else {
                hash.add(row, static_cast<size_t>(width) * bytes);
            }
        };
        for (int y = 0; y < height; ++y) {
            add_row(frame.planes[0] + static_cast<ptrdiff_t>(y) * frame.strides[0]);
        }
        for (int y = 0; y < height / 2; ++y) {
            const uint8_t *u = frame.planes[1] + static_cast<ptrdiff_t>(y) * frame.strides[1];
            if (frame.interleaved) {
                add_row(u);
                continue;
            }
            const uint8_t *v = frame.planes[2] + static_cast<ptrdiff_t>(y) * frame.strides[2];
            for (int x = 0; x < width / 2; ++x) {
                if (bytes == 2) {
                    const auto *wide_u = reinterpret_cast<const uint16_t *>(u);
                    const auto *wide_v = reinterpret_cast<const uint16_t *>(v);
                    wide[2 * x] = static_cast<uint16_t>(wide_u[x] << 6);
                    wide[2 * x + 1] = static_cast<uint16_t>(wide_v[x] << 6);
                } else {
                    narrow[2 * x] = u[x];
                    narrow[2 * x + 1] = v[x];
                }
            }
            if (bytes == 2) {
                hash.add(wide.data(), static_cast<size_t>(width) * 2);
            } else {
                hash.add(narrow.data(), width);
            }
        }
    }

    ComPtr<ID3D11Texture2D> create_texture(DXGI_FORMAT format, int width, int height,
                                           bool readable) {
        D3D11_TEXTURE2D_DESC desc{};
        desc.Width = width;
        desc.Height = height;
        desc.MipLevels = desc.ArraySize = 1;
        desc.Format = format;
        desc.SampleDesc.Count = 1;
        desc.Usage = readable ? D3D11_USAGE_STAGING : D3D11_USAGE_DEFAULT;
        desc.CPUAccessFlags = readable ? D3D11_CPU_ACCESS_READ : 0;
        desc.BindFlags = readable ? 0 : D3D11_BIND_RENDER_TARGET;
        ComPtr<ID3D11Texture2D> texture;
        check(device_.device->CreateTexture2D(&desc, nullptr, &texture), "CreateTexture2D");
        return texture;
    }

    void prepare_drawing() {
        check(device_.device.As(&video_device_), "ID3D11VideoDevice");
        check(device_.context.As(&video_context_), "ID3D11VideoContext1");
        D3D11_VIDEO_PROCESSOR_CONTENT_DESC content{};
        content.InputFrameFormat = D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE;
        content.InputFrameRate = content.OutputFrameRate = {30, 1};
        content.InputWidth = options_.width();
        content.InputHeight = options_.height();
        content.OutputWidth = options_.view_width;
        content.OutputHeight = options_.view_height;
        content.Usage = D3D11_VIDEO_USAGE_PLAYBACK_NORMAL;
        check(video_device_->CreateVideoProcessorEnumerator(&content, &enumerator_), "enumerator");
        check(video_device_->CreateVideoProcessor(enumerator_.Get(), 0, &processor_), "processor");
        for (int i = 0; i < RING; ++i) {
            targets_[i] = create_texture(DXGI_FORMAT_B8G8R8A8_UNORM, options_.view_width,
                                         options_.view_height, false);
            D3D11_QUERY_DESC query{D3D11_QUERY_EVENT, 0};
            check(device_.device->CreateQuery(&query, &finished_[i]), "CreateQuery");
        }
        const RECT source{rect_.left, rect_.top, rect_.left + rect_.width,
                          rect_.top + rect_.height};
        const RECT target{0, 0, options_.view_width, options_.view_height};
        auto *processor = processor_.Get();
        video_context_->VideoProcessorSetStreamSourceRect(processor, 0, TRUE, &source);
        video_context_->VideoProcessorSetStreamDestRect(processor, 0, TRUE, &target);
        video_context_->VideoProcessorSetOutputTargetRect(processor, TRUE, &target);
        video_context_->VideoProcessorSetStreamAutoProcessingMode(processor, 0, FALSE);
        video_context_->VideoProcessorSetStreamColorSpace1(
            processor, 0, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
        video_context_->VideoProcessorSetOutputColorSpace1(
            processor, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
    }

    ID3D11Texture2D *draw(const Frame &frame, int64_t target_index) {
        if (!processor_) {
            prepare_drawing();
        }
        ID3D11Texture2D *target = targets_[target_index].Get();
        auto &output = outputs_[target];
        if (!output) {
            D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC desc{};
            desc.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D;
            check(video_device_->CreateVideoProcessorOutputView(target, enumerator_.Get(), &desc,
                                                                &output),
                  "output view");
        }
        auto &input = inputs_[{frame.texture.Get(), frame.slice}];
        if (!input) {
            D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC desc{};
            desc.ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D;
            desc.Texture2D.ArraySlice = frame.slice;
            check(video_device_->CreateVideoProcessorInputView(
                      frame.texture.Get(), enumerator_.Get(), &desc, &input),
                  "input view");
        }
        D3D11_VIDEO_PROCESSOR_STREAM stream{};
        stream.Enable = TRUE;
        stream.pInputSurface = input.Get();
        check(video_context_->VideoProcessorBlt(processor_.Get(), output.Get(), 0, 1, &stream),
              "VideoProcessorBlt");
        return target;
    }

    void wait_for_chip() {
        const auto wait = [&](int64_t at) {
            while (device_.context->GetData(finished_[at % RING].Get(), nullptr, 0, 0) == S_FALSE) {
                std::this_thread::sleep_for(std::chrono::microseconds(200));
            }
        };
        device_.context->End(finished_[position_ % RING].Get());
        device_.context->Flush();
        ++position_;
        if (position_ >= RING) {
            wait(position_ - RING);
        }
    }

    void copy_out(ID3D11Texture2D *source, UINT slice, bool video) {
        if (video) {
            D3D11_TEXTURE2D_DESC desc;
            source->GetDesc(&desc);
            coded_height_ = desc.Height;
            if (!staging_[0]) {
                for (auto &staging : staging_) {
                    staging = create_texture(desc.Format, desc.Width, desc.Height, true);
                }
            }
        } else if (!staging_[0]) {
            for (auto &staging : staging_) {
                staging = create_texture(DXGI_FORMAT_B8G8R8A8_UNORM, options_.view_width,
                                         options_.view_height, true);
            }
        }
        if (pending_.size() == RING) {
            read_oldest();
        }
        auto &staging = staging_[position_++ % RING];
        device_.context->CopySubresourceRegion(staging.Get(), 0, 0, 0, 0, source, slice, nullptr);
        device_.context->Flush();
        pending_.push_back({staging, video});
        if (options_.hash) {
            read_oldest();
        }
    }

    void read_oldest() {
        const Pending pending = pending_.front();
        pending_.pop_front();
        D3D11_MAPPED_SUBRESOURCE mapped{};
        check(device_.context->Map(pending.staging.Get(), 0, D3D11_MAP_READ, 0, &mapped), "Map");
        const auto *start = static_cast<const uint8_t *>(mapped.pData);
        const int bytes = options_.ten_bit() ? 2 : 1;
        const int width = pending.video ? options_.width() : options_.view_width;
        const int height = pending.video ? options_.height() : options_.view_height;
        const size_t row_bytes = static_cast<size_t>(width) * (pending.video ? bytes : 4);
        const size_t rows = pending.video ? height * 3 / 2 : height;
        memory_.resize(row_bytes * rows);
        for (size_t row = 0; row < rows; ++row) {
            const size_t source_row =
                pending.video && row >= static_cast<size_t>(height) ? row - height + coded_height_
                                                                    : row;
            std::memcpy(memory_.data() + row * row_bytes, start + source_row * mapped.RowPitch,
                        row_bytes);
        }
        device_.context->Unmap(pending.staging.Get(), 0);
        picture_width_ = width;
        picture_height_ = height;
        if (options_.hash && pending.video) {
            for (size_t row = 0; row < rows; ++row) {
                hash.add(memory_.data() + row * row_bytes, row_bytes);
            }
        }
    }

    Options options_;
    Device device_;
    SourceRect rect_;
    ComPtr<ID3D11VideoDevice> video_device_;
    ComPtr<ID3D11VideoContext1> video_context_;
    ComPtr<ID3D11VideoProcessorEnumerator> enumerator_;
    ComPtr<ID3D11VideoProcessor> processor_;
    std::array<ComPtr<ID3D11Texture2D>, RING> targets_;
    std::array<ComPtr<ID3D11Texture2D>, RING> staging_;
    std::array<ComPtr<ID3D11Query>, RING> finished_;
    std::map<ID3D11Texture2D *, ComPtr<ID3D11VideoProcessorOutputView>> outputs_;
    std::map<std::pair<ID3D11Texture2D *, UINT>, ComPtr<ID3D11VideoProcessorInputView>> inputs_;
    std::deque<Pending> pending_;
    std::vector<uint8_t> memory_;
    int64_t position_ = 0;
    UINT coded_height_ = 0;
    int picture_width_ = 0;
    int picture_height_ = 0;
};

std::vector<uint8_t> read_file(const std::string &path) {
    FILE *file = std::fopen(path.c_str(), "rb");
    if (!file) {
        fail("cannot open " + path);
    }
    std::fseek(file, 0, SEEK_END);
    std::vector<uint8_t> bytes(static_cast<size_t>(std::ftell(file)));
    std::fseek(file, 0, SEEK_SET);
    const size_t got = std::fread(bytes.data(), 1, bytes.size(), file);
    std::fclose(file);
    bytes.resize(got);
    return bytes;
}

std::vector<std::pair<size_t, size_t>> access_units(const std::vector<uint8_t> &bytes, bool hevc) {
    std::vector<size_t> starts;
    for (size_t i = 0; i + 5 < bytes.size(); ++i) {
        if (bytes[i] || bytes[i + 1] || bytes[i + 2] || bytes[i + 3] != 1) {
            continue;
        }
        const uint8_t type = bytes[i + 4];
        if (hevc ? type == 0x46 : type == 0x09) {
            starts.push_back(i);
        }
    }
    std::vector<std::pair<size_t, size_t>> units;
    for (size_t i = 0; i < starts.size(); ++i) {
        const size_t end = i + 1 < starts.size() ? starts[i + 1] : bytes.size();
        units.emplace_back(starts[i], end - starts[i]);
    }
    return units;
}

double process_cpu_seconds() {
    FILETIME created, exited, kernel, user;
    GetProcessTimes(GetCurrentProcess(), &created, &exited, &kernel, &user);
    const auto seconds = [](const FILETIME &time) {
        return (static_cast<uint64_t>(time.dwHighDateTime) << 32 | time.dwLowDateTime) / 1e7;
    };
    return seconds(kernel) + seconds(user);
}

class ChipUse {
public:
    void start() {
        PdhOpenQueryW(nullptr, 0, &query_);
        PdhAddEnglishCounterW(query_, L"\\GPU Engine(*)\\Utilization Percentage", 0, &counter_);
        PdhCollectQueryData(query_);
    }

    std::map<std::string, double> stop() {
        std::map<std::string, double> by_engine;
        PdhCollectQueryData(query_);
        DWORD size = 0, count = 0;
        PdhGetFormattedCounterArrayW(counter_, PDH_FMT_DOUBLE, &size, &count, nullptr);
        std::vector<uint8_t> storage(size);
        auto *items = reinterpret_cast<PDH_FMT_COUNTERVALUE_ITEM_W *>(storage.data());
        if (PdhGetFormattedCounterArrayW(counter_, PDH_FMT_DOUBLE, &size, &count, items) ==
            ERROR_SUCCESS) {
            const std::wstring own = L"pid_" + std::to_wstring(GetCurrentProcessId()) + L"_";
            for (DWORD i = 0; i < count; ++i) {
                const std::wstring name = items[i].szName;
                const size_t type = name.find(L"engtype_");
                if (name.rfind(own, 0) == 0 && type != std::wstring::npos) {
                    const std::wstring engine = name.substr(type + 8);
                    by_engine[std::string(engine.begin(), engine.end())] +=
                        items[i].FmtValue.doubleValue;
                }
            }
        }
        PdhCloseQuery(query_);
        return by_engine;
    }

private:
    PDH_HQUERY query_ = nullptr;
    PDH_HCOUNTER counter_ = nullptr;
};

Options parse(int argc, char **argv) {
    if (argc < 4) {
        fail("usage: video_decode_trial <ff-sw|ff-hw|mf-sw|mf-hw> <none|full|small|chip> <clip> "
             "[--adapter N|-1] [--view W H] [--fps N] [--loops N] [--hash] [--dump file.bmp]");
    }
    Options options;
    options.decoder = argv[1];
    options.handover = argv[2];
    options.clip = argv[3];
    for (int i = 4; i < argc; ++i) {
        const std::string flag = argv[i];
        if (flag == "--adapter") {
            options.adapter = std::atoi(argv[++i]);
        } else if (flag == "--view") {
            options.view_width = std::atoi(argv[++i]);
            options.view_height = std::atoi(argv[++i]);
        } else if (flag == "--fps") {
            options.fps = std::atof(argv[++i]);
        } else if (flag == "--loops") {
            options.loops = std::atoi(argv[++i]);
        } else if (flag == "--hash") {
            options.hash = true;
        } else if (flag == "--dump") {
            options.dump = argv[++i];
        } else {
            fail("unknown option " + flag);
        }
    }
    return options;
}

}

int main(int argc, char **argv) {
    const Options options = parse(argc, argv);
    av_log_set_level(AV_LOG_ERROR);
    check(CoInitializeEx(nullptr, COINIT_MULTITHREADED), "CoInitializeEx");
    timeBeginPeriod(1);

    const std::vector<uint8_t> bytes = read_file(options.clip);
    const auto units = access_units(bytes, options.hevc());
    const Device device = create_device(options.adapter);
    const bool chip = options.decoder == "ff-hw" || options.decoder == "mf-hw";
    std::unique_ptr<Decoder> decoder;
    if (options.decoder.rfind("ff", 0) == 0) {
        decoder = std::make_unique<FfmpegDecoder>(options, chip ? &device : nullptr);
    } else {
        decoder = std::make_unique<WindowsDecoder>(options, chip ? &device : nullptr);
    }
    Handover handover(options, device);
    const FrameSink sink = [&](const Frame &frame) { handover.take(frame); };

    ChipUse chip_use;
    chip_use.start();
    const double cpu_before = process_cpu_seconds();
    const auto began = Clock::now();
    double worst_ms = 0;
    int late = 0;
    int64_t index = 0;
    for (int loop = 0; loop < options.loops; ++loop) {
        for (const auto &[offset, length] : units) {
            const auto due = options.fps > 0
                                 ? began + std::chrono::duration_cast<Clock::duration>(
                                               std::chrono::duration<double>(index / options.fps))
                                 : Clock::now();
            std::this_thread::sleep_until(due);
            decoder->decode(bytes.data() + offset, length, index, sink);
            const double took =
                std::chrono::duration<double, std::milli>(Clock::now() - due).count();
            worst_ms = std::max(worst_ms, took);
            if (options.fps > 0 && took > 1000 / options.fps) {
                ++late;
            }
            ++index;
        }
        decoder->finish(sink);
    }
    handover.drain();
    const double seconds = std::chrono::duration<double>(Clock::now() - began).count();
    const double cpu = process_cpu_seconds() - cpu_before;
    const auto engines = chip_use.stop();
    PROCESS_MEMORY_COUNTERS_EX memory{};
    GetProcessMemoryInfo(GetCurrentProcess(), reinterpret_cast<PROCESS_MEMORY_COUNTERS *>(&memory),
                         sizeof(memory));

    std::printf("%-5s %-5s %-18s %-34s %-32s frames %lld/%zu  %7.1f fps  cpu %6.2f ms/frame  "
                "%5.2f cores  late %d  worst %.0f ms  private %zu MB",
                options.decoder.c_str(), options.handover.c_str(),
                options.clip.substr(options.clip.find_last_of("/\\") + 1).c_str(),
                device.name.c_str(), decoder->description().c_str(),
                static_cast<long long>(handover.frames), units.size() * options.loops,
                handover.frames / seconds, cpu * 1000 / std::max<int64_t>(handover.frames, 1),
                cpu / seconds, late, worst_ms, memory.PrivateUsage >> 20);
    for (const auto &[engine, use] : engines) {
        if (use >= 0.5) {
            std::printf("  %s %.0f%%", engine.c_str(), use);
        }
    }
    if (options.hash) {
        std::printf("  hash %016llx", static_cast<unsigned long long>(handover.hash.value));
    }
    std::printf("\n");
    if (!options.dump.empty()) {
        handover.save_picture(options.dump);
    }
    return 0;
}
