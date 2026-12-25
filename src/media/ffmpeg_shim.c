#ifdef _WIN32
#define COBJMACROS
#define INITGUID
#include <windows.h>
#include <timeapi.h>
#include <d3d11_4.h>
#include <libavutil/hwcontext.h>
#include <libavutil/hwcontext_d3d11va.h>
#endif

#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/channel_layout.h>
#include <libavutil/error.h>
#include <libavutil/log.h>
#include <libavutil/mathematics.h>
#include <libavutil/mem.h>
#include <libavutil/opt.h>
#include <libavutil/samplefmt.h>
#include <libswresample/swresample.h>

#include <limits.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef void (*WdPacketCallback)(
    void *userdata,
    const uint8_t *data,
    size_t len,
    int64_t pts_us,
    int64_t dts_us,
    int64_t duration_us,
    int is_keyframe
);

typedef int (*WdIoWriteFn)(void *opaque, const uint8_t *buf, int buf_size);
typedef int64_t (*WdIoSeekFn)(void *opaque, int64_t offset, int whence);

static void write_err(char *err_buf, size_t err_cap, const char *prefix, int av_err) {
    if (!err_buf || err_cap == 0) {
        return;
    }
    if (av_err < 0) {
        char av_msg[AV_ERROR_MAX_STRING_SIZE];
        av_strerror(av_err, av_msg, sizeof(av_msg));
        snprintf(err_buf, err_cap, "%s: %s", prefix, av_msg);
    } else {
        snprintf(err_buf, err_cap, "%s", prefix);
    }
}

typedef struct WdAudioEncoder {
    AVCodecContext *ctx;
    SwrContext *swr;
    AVFrame *frame;
    AVPacket *pkt;
    int16_t *pcm_fifo;
    size_t fifo_frames;
    size_t fifo_cap_frames;
    uint8_t partial_bytes[16];
    size_t partial_len;
    int64_t next_pts;
    int has_base_pts;
    int sample_rate;
    int channels;
    int frame_size;
} WdAudioEncoder;

static int drain_encoder_packets(
    WdAudioEncoder *enc,
    WdPacketCallback cb,
    void *userdata,
    char *err_buf,
    size_t err_cap
) {
    AVRational us_tb = {1, 1000000};
    for (;;) {
        int ret = avcodec_receive_packet(enc->ctx, enc->pkt);
        if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
            return 0;
        }
        if (ret < 0) {
            write_err(err_buf, err_cap, "avcodec_receive_packet failed", ret);
            return ret;
        }
        int64_t raw_pts = enc->pkt->pts != AV_NOPTS_VALUE
            ? enc->pkt->pts + (int64_t)enc->ctx->initial_padding
            : 0;
        if (raw_pts < 0) {
            raw_pts = 0;
        }
        int64_t pts_us = av_rescale_q(raw_pts, enc->ctx->time_base, us_tb);
        int64_t raw_dts = enc->pkt->dts != AV_NOPTS_VALUE
            ? enc->pkt->dts + (int64_t)enc->ctx->initial_padding
            : raw_pts;
        if (raw_dts < 0) {
            raw_dts = 0;
        }
        int64_t dts_us = av_rescale_q(raw_dts, enc->ctx->time_base, us_tb);
        int64_t dur_us = enc->pkt->duration > 0
            ? av_rescale_q(enc->pkt->duration, enc->ctx->time_base, us_tb)
            : 0;
        int is_key = (enc->pkt->flags & AV_PKT_FLAG_KEY) ? 1 : 0;
        if (cb && enc->pkt->data && enc->pkt->size > 0) {
            cb(userdata, enc->pkt->data, (size_t)enc->pkt->size, pts_us, dts_us, dur_us, is_key);
        }
        av_packet_unref(enc->pkt);
    }
}

static int encode_fifo_chunk(
    WdAudioEncoder *enc,
    size_t nb_frames,
    WdPacketCallback cb,
    void *userdata,
    char *err_buf,
    size_t err_cap
) {
    int ret = av_frame_make_writable(enc->frame);
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_frame_make_writable failed", ret);
        return ret;
    }
    enc->frame->nb_samples = (int)nb_frames;
    const uint8_t *in_planes[1];
    in_planes[0] = (const uint8_t *)enc->pcm_fifo;
    ret = swr_convert(
        enc->swr,
        enc->frame->data,
        (int)nb_frames,
        in_planes,
        (int)nb_frames
    );
    if (ret < 0) {
        write_err(err_buf, err_cap, "swr_convert failed", ret);
        return ret;
    }
    enc->frame->nb_samples = ret;
    enc->frame->pts = enc->next_pts;
    enc->next_pts += ret;

    ret = avcodec_send_frame(enc->ctx, enc->frame);
    if (ret < 0) {
        write_err(err_buf, err_cap, "avcodec_send_frame failed", ret);
        return ret;
    }
    return drain_encoder_packets(enc, cb, userdata, err_buf, err_cap);
}

void wd_aac_encoder_destroy(WdAudioEncoder *enc) {
    if (!enc) {
        return;
    }
    if (enc->swr) {
        swr_free(&enc->swr);
    }
    if (enc->frame) {
        av_frame_free(&enc->frame);
    }
    if (enc->pkt) {
        av_packet_free(&enc->pkt);
    }
    if (enc->ctx) {
        avcodec_free_context(&enc->ctx);
    }
    free(enc->pcm_fifo);
    free(enc);
}

WdAudioEncoder *wd_aac_encoder_create(
    int sample_rate,
    int channels,
    int bit_rate,
    char *err_buf,
    size_t err_cap
) {
    av_log_set_level(AV_LOG_ERROR);

    if (sample_rate <= 0 || channels < 1 || channels > 2) {
        write_err(err_buf, err_cap, "invalid AAC encoder audio parameters", 0);
        return NULL;
    }

    const AVCodec *codec = avcodec_find_encoder(AV_CODEC_ID_AAC);
    if (!codec) {
        write_err(err_buf, err_cap, "AAC encoder not compiled into FFmpeg", 0);
        return NULL;
    }

    WdAudioEncoder *enc = (WdAudioEncoder *)calloc(1, sizeof(WdAudioEncoder));
    if (!enc) {
        write_err(err_buf, err_cap, "out of memory allocating WdAudioEncoder", 0);
        return NULL;
    }

    enc->ctx = avcodec_alloc_context3(codec);
    if (!enc->ctx) {
        write_err(err_buf, err_cap, "avcodec_alloc_context3 failed", 0);
        wd_aac_encoder_destroy(enc);
        return NULL;
    }

    enc->ctx->sample_fmt = AV_SAMPLE_FMT_FLTP;
    enc->ctx->sample_rate = sample_rate;
    enc->ctx->bit_rate = bit_rate > 0 ? bit_rate : 128000;
    enc->ctx->time_base = (AVRational){1, sample_rate};
    enc->ctx->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    av_channel_layout_default(&enc->ctx->ch_layout, channels);

    int ret = avcodec_open2(enc->ctx, codec, NULL);
    if (ret < 0) {
        write_err(err_buf, err_cap, "avcodec_open2(aac) failed", ret);
        wd_aac_encoder_destroy(enc);
        return NULL;
    }

    enc->sample_rate = sample_rate;
    enc->channels = channels;
    enc->frame_size = enc->ctx->frame_size > 0 ? enc->ctx->frame_size : 1024;

    ret = swr_alloc_set_opts2(
        &enc->swr,
        &enc->ctx->ch_layout,
        AV_SAMPLE_FMT_FLTP,
        sample_rate,
        &enc->ctx->ch_layout,
        AV_SAMPLE_FMT_S16,
        sample_rate,
        0,
        NULL
    );
    if (ret < 0 || !enc->swr) {
        write_err(err_buf, err_cap, "swr_alloc_set_opts2 failed", ret);
        wd_aac_encoder_destroy(enc);
        return NULL;
    }
    ret = swr_init(enc->swr);
    if (ret < 0) {
        write_err(err_buf, err_cap, "swr_init failed", ret);
        wd_aac_encoder_destroy(enc);
        return NULL;
    }

    enc->frame = av_frame_alloc();
    enc->pkt = av_packet_alloc();
    if (!enc->frame || !enc->pkt) {
        write_err(err_buf, err_cap, "av_frame_alloc/av_packet_alloc failed", 0);
        wd_aac_encoder_destroy(enc);
        return NULL;
    }

    enc->frame->nb_samples = enc->frame_size;
    enc->frame->format = AV_SAMPLE_FMT_FLTP;
    enc->frame->sample_rate = sample_rate;
    ret = av_channel_layout_copy(&enc->frame->ch_layout, &enc->ctx->ch_layout);
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_channel_layout_copy failed", ret);
        wd_aac_encoder_destroy(enc);
        return NULL;
    }
    ret = av_frame_get_buffer(enc->frame, 0);
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_frame_get_buffer failed", ret);
        wd_aac_encoder_destroy(enc);
        return NULL;
    }

    return enc;
}

const uint8_t *wd_aac_encoder_extradata(const WdAudioEncoder *enc, size_t *out_len) {
    if (!enc || !enc->ctx || !enc->ctx->extradata || enc->ctx->extradata_size <= 0) {
        if (out_len) {
            *out_len = 0;
        }
        return NULL;
    }
    if (out_len) {
        *out_len = (size_t)enc->ctx->extradata_size;
    }
    return enc->ctx->extradata;
}

int wd_aac_encoder_frame_size(const WdAudioEncoder *enc) {
    return enc ? enc->frame_size : 1024;
}

int wd_aac_encoder_push_s16(
    WdAudioEncoder *enc,
    const uint8_t *pcm_bytes,
    size_t byte_len,
    int64_t pts_us,
    WdPacketCallback cb,
    void *userdata,
    char *err_buf,
    size_t err_cap
) {
    if (!enc) {
        write_err(err_buf, err_cap, "null encoder", 0);
        return -1;
    }
    size_t frame_bytes = (size_t)enc->channels * sizeof(int16_t);
    if (!pcm_bytes || byte_len == 0) {
        return 0;
    }

    size_t total_bytes = enc->partial_len + byte_len;
    if (total_bytes < enc->partial_len) {
        write_err(err_buf, err_cap, "PCM byte length overflow", 0);
        return AVERROR(EINVAL);
    }
    size_t in_frames = total_bytes / frame_bytes;
    size_t rem_bytes = total_bytes % frame_bytes;
    if (in_frames == 0) {
        memcpy(enc->partial_bytes + enc->partial_len, pcm_bytes, byte_len);
        enc->partial_len += byte_len;
        return 0;
    }

    AVRational us_tb = {1, 1000000};
    int64_t in_pts = av_rescale_q(pts_us, us_tb, enc->ctx->time_base);
    if (!enc->has_base_pts) {
        enc->next_pts = in_pts;
        enc->has_base_pts = 1;
    } else {
        int64_t expected = enc->next_pts + (int64_t)enc->fifo_frames;
        if (in_pts > expected + (int64_t)enc->frame_size) {
            enc->next_pts = in_pts - (int64_t)enc->fifo_frames;
        }
    }

    if (in_frames > SIZE_MAX - enc->fifo_frames) {
        write_err(err_buf, err_cap, "PCM FIFO size overflow", 0);
        return AVERROR(ENOMEM);
    }
    size_t needed = enc->fifo_frames + in_frames;
    if (needed > enc->fifo_cap_frames) {
        size_t max_frames = SIZE_MAX / frame_bytes;
        if (needed > max_frames) {
            write_err(err_buf, err_cap, "PCM FIFO exceeds addressable memory", 0);
            return AVERROR(ENOMEM);
        }
        size_t new_cap = enc->fifo_cap_frames > 0 ? enc->fifo_cap_frames : (size_t)enc->frame_size * 2;
        while (new_cap < needed) {
            if (new_cap > max_frames / 2) {
                new_cap = needed;
                break;
            }
            new_cap *= 2;
        }
        int16_t *grown = (int16_t *)realloc(enc->pcm_fifo, new_cap * frame_bytes);
        if (!grown) {
            write_err(err_buf, err_cap, "out of memory growing PCM FIFO", 0);
            return AVERROR(ENOMEM);
        }
        enc->pcm_fifo = grown;
        enc->fifo_cap_frames = new_cap;
    }

    uint8_t *dst_bytes = (uint8_t *)(enc->pcm_fifo + enc->fifo_frames * (size_t)enc->channels);
    size_t consume_from_input = in_frames * frame_bytes - enc->partial_len;
    if (enc->partial_len > 0) {
        memcpy(dst_bytes, enc->partial_bytes, enc->partial_len);
        dst_bytes += enc->partial_len;
        enc->partial_len = 0;
    }
    if (consume_from_input > 0) {
        memcpy(dst_bytes, pcm_bytes, consume_from_input);
    }
    if (rem_bytes > 0) {
        memcpy(enc->partial_bytes, pcm_bytes + consume_from_input, rem_bytes);
        enc->partial_len = rem_bytes;
    }
    enc->fifo_frames += in_frames;

    size_t chunk_frames = (size_t)enc->frame_size;
    while (enc->fifo_frames >= chunk_frames) {
        int ret = encode_fifo_chunk(enc, chunk_frames, cb, userdata, err_buf, err_cap);
        if (ret < 0) {
            return ret;
        }
        enc->fifo_frames -= chunk_frames;
        if (enc->fifo_frames > 0) {
            memmove(
                enc->pcm_fifo,
                enc->pcm_fifo + chunk_frames * (size_t)enc->channels,
                enc->fifo_frames * frame_bytes
            );
        }
    }
    return 0;
}

int wd_aac_encoder_flush(
    WdAudioEncoder *enc,
    WdPacketCallback cb,
    void *userdata,
    char *err_buf,
    size_t err_cap
) {
    if (!enc) {
        write_err(err_buf, err_cap, "null encoder", 0);
        return -1;
    }
    if (enc->fifo_frames > 0) {
        size_t send_frames = enc->fifo_frames;
        if (!(enc->ctx->codec->capabilities & AV_CODEC_CAP_SMALL_LAST_FRAME)
            && send_frames < (size_t)enc->frame_size) {
            size_t frame_bytes = (size_t)enc->channels * sizeof(int16_t);
            if ((size_t)enc->frame_size > enc->fifo_cap_frames) {
                int16_t *grown = (int16_t *)realloc(enc->pcm_fifo, (size_t)enc->frame_size * frame_bytes);
                if (!grown) {
                    write_err(err_buf, err_cap, "out of memory padding final AAC frame", 0);
                    return AVERROR(ENOMEM);
                }
                enc->pcm_fifo = grown;
                enc->fifo_cap_frames = (size_t)enc->frame_size;
            }
            memset(
                enc->pcm_fifo + send_frames * (size_t)enc->channels,
                0,
                ((size_t)enc->frame_size - send_frames) * frame_bytes
            );
            send_frames = (size_t)enc->frame_size;
        }
        int ret = encode_fifo_chunk(enc, send_frames, cb, userdata, err_buf, err_cap);
        enc->fifo_frames = 0;
        if (ret < 0) {
            return ret;
        }
    }

    int ret = avcodec_send_frame(enc->ctx, NULL);
    if (ret < 0 && ret != AVERROR_EOF) {
        write_err(err_buf, err_cap, "avcodec_send_frame(NULL) flush failed", ret);
        return ret;
    }
    return drain_encoder_packets(enc, cb, userdata, err_buf, err_cap);
}

typedef struct WdMuxer {
    AVFormatContext *fmt_ctx;
    AVPacket *pkt;
    int64_t *last_dts;
    size_t track_count;
    int started;
    int stopped;
} WdMuxer;

void wd_muxer_destroy(WdMuxer *mux) {
    if (!mux) {
        return;
    }
    if (mux->started && !mux->stopped && mux->fmt_ctx) {
        av_write_trailer(mux->fmt_ctx);
        if (mux->fmt_ctx->pb) {
            avio_flush(mux->fmt_ctx->pb);
        }
        mux->stopped = 1;
    }
    if (mux->pkt) {
        av_packet_free(&mux->pkt);
    }
    if (mux->fmt_ctx) {
        if (mux->fmt_ctx->pb) {
            av_freep(&mux->fmt_ctx->pb->buffer);
            avio_context_free(&mux->fmt_ctx->pb);
        }
        avformat_free_context(mux->fmt_ctx);
    }
    free(mux->last_dts);
    free(mux);
}

WdMuxer *wd_muxer_create(
    const char *format_name,
    WdIoWriteFn write_fn,
    WdIoSeekFn seek_fn,
    void *io_opaque,
    char *err_buf,
    size_t err_cap
) {
    av_log_set_level(AV_LOG_ERROR);

    if (!format_name || !write_fn) {
        write_err(err_buf, err_cap, "invalid muxer arguments", 0);
        return NULL;
    }

    WdMuxer *mux = (WdMuxer *)calloc(1, sizeof(WdMuxer));
    if (!mux) {
        write_err(err_buf, err_cap, "out of memory allocating WdMuxer", 0);
        return NULL;
    }

    int ret = avformat_alloc_output_context2(&mux->fmt_ctx, NULL, format_name, NULL);
    if (ret < 0 || !mux->fmt_ctx) {
        write_err(err_buf, err_cap, "avformat_alloc_output_context2 failed", ret);
        wd_muxer_destroy(mux);
        return NULL;
    }

    const int avio_buf_size = 32768;
    unsigned char *avio_buf = (unsigned char *)av_malloc((size_t)avio_buf_size);
    if (!avio_buf) {
        write_err(err_buf, err_cap, "out of memory allocating AVIO buffer", 0);
        wd_muxer_destroy(mux);
        return NULL;
    }

    AVIOContext *avio_ctx = avio_alloc_context(
        avio_buf,
        avio_buf_size,
        1,
        io_opaque,
        NULL,
        write_fn,
        seek_fn
    );
    if (!avio_ctx) {
        av_free(avio_buf);
        write_err(err_buf, err_cap, "avio_alloc_context failed", 0);
        wd_muxer_destroy(mux);
        return NULL;
    }
    avio_ctx->seekable = seek_fn ? AVIO_SEEKABLE_NORMAL : 0;

    mux->fmt_ctx->pb = avio_ctx;
    mux->fmt_ctx->flags |= AVFMT_FLAG_CUSTOM_IO;

    mux->pkt = av_packet_alloc();
    if (!mux->pkt) {
        write_err(err_buf, err_cap, "av_packet_alloc failed", 0);
        wd_muxer_destroy(mux);
        return NULL;
    }

    return mux;
}

int wd_muxer_add_aac_track(
    WdMuxer *mux,
    int sample_rate,
    int channels,
    int bit_rate,
    const uint8_t *csd0,
    size_t csd0_len,
    char *err_buf,
    size_t err_cap
) {
    if (!mux || !mux->fmt_ctx || mux->started) {
        write_err(err_buf, err_cap, "muxer cannot add track in current state", 0);
        return -1;
    }
    if (sample_rate <= 0 || channels < 1 || channels > 2) {
        write_err(err_buf, err_cap, "invalid AAC track parameters", 0);
        return -1;
    }

    if (csd0 && csd0_len > (size_t)(INT_MAX - AV_INPUT_BUFFER_PADDING_SIZE)) {
        write_err(err_buf, err_cap, "extradata exceeds maximum size", 0);
        return -1;
    }

    uint8_t *extra = NULL;
    if (csd0 && csd0_len > 0) {
        extra = (uint8_t *)av_mallocz(csd0_len + AV_INPUT_BUFFER_PADDING_SIZE);
        if (!extra) {
            write_err(err_buf, err_cap, "out of memory allocating track extradata", 0);
            return -1;
        }
        memcpy(extra, csd0, csd0_len);
    }

    size_t next_count = mux->track_count + 1;
    int64_t *grown = (int64_t *)realloc(mux->last_dts, next_count * sizeof(int64_t));
    if (!grown) {
        av_free(extra);
        write_err(err_buf, err_cap, "out of memory growing muxer track table", 0);
        return -1;
    }
    grown[mux->track_count] = AV_NOPTS_VALUE;
    mux->last_dts = grown;

    AVStream *st = avformat_new_stream(mux->fmt_ctx, NULL);
    if (!st) {
        av_free(extra);
        write_err(err_buf, err_cap, "avformat_new_stream failed", 0);
        return -1;
    }

    st->time_base = (AVRational){1, sample_rate};
    st->codecpar->codec_type = AVMEDIA_TYPE_AUDIO;
    st->codecpar->codec_id = AV_CODEC_ID_AAC;
    st->codecpar->sample_rate = sample_rate;
    st->codecpar->bit_rate = bit_rate > 0 ? bit_rate : 128000;
    st->codecpar->frame_size = 1024;
    av_channel_layout_default(&st->codecpar->ch_layout, channels);

    if (extra) {
        st->codecpar->extradata = extra;
        st->codecpar->extradata_size = (int)csd0_len;
    }

    mux->track_count = next_count;
    return st->index;
}

int wd_muxer_start(WdMuxer *mux, char *err_buf, size_t err_cap) {
    if (!mux || !mux->fmt_ctx || mux->started) {
        write_err(err_buf, err_cap, "muxer cannot start in current state", 0);
        return -1;
    }
    int ret = avformat_write_header(mux->fmt_ctx, NULL);
    if (ret < 0) {
        write_err(err_buf, err_cap, "avformat_write_header failed", ret);
        return ret;
    }
    mux->started = 1;
    return 0;
}

int wd_muxer_write_sample(
    WdMuxer *mux,
    int track_index,
    const uint8_t *data,
    size_t len,
    int64_t pts_us,
    int is_keyframe,
    char *err_buf,
    size_t err_cap
) {
    if (!mux || !mux->fmt_ctx || !mux->started || mux->stopped) {
        write_err(err_buf, err_cap, "muxer is not started", 0);
        return -1;
    }
    if (track_index < 0 || (size_t)track_index >= mux->track_count) {
        write_err(err_buf, err_cap, "invalid muxer track index", 0);
        return -1;
    }
    if (!data || len == 0) {
        return 0;
    }
    if (len > (size_t)INT_MAX) {
        write_err(err_buf, err_cap, "sample payload exceeds INT_MAX", 0);
        return AVERROR(EINVAL);
    }

    AVStream *st = mux->fmt_ctx->streams[track_index];
    AVRational us_tb = {1, 1000000};
    int64_t ts = av_rescale_q(pts_us, us_tb, st->time_base);
    if (mux->last_dts[track_index] != AV_NOPTS_VALUE && ts <= mux->last_dts[track_index]) {
        ts = mux->last_dts[track_index] + 1;
    }
    mux->last_dts[track_index] = ts;

    int ret = av_new_packet(mux->pkt, (int)len);
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_new_packet failed", ret);
        return ret;
    }
    memcpy(mux->pkt->data, data, len);
    mux->pkt->stream_index = track_index;
    mux->pkt->pts = ts;
    mux->pkt->dts = ts;
    mux->pkt->duration = st->codecpar->frame_size > 0
        ? av_rescale_q(st->codecpar->frame_size, (AVRational){1, st->codecpar->sample_rate}, st->time_base)
        : 0;
    mux->pkt->flags = is_keyframe ? AV_PKT_FLAG_KEY : 0;

    ret = av_interleaved_write_frame(mux->fmt_ctx, mux->pkt);
    av_packet_unref(mux->pkt);
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_interleaved_write_frame failed", ret);
        return ret;
    }
    return 0;
}

int wd_muxer_stop(WdMuxer *mux, char *err_buf, size_t err_cap) {
    if (!mux || !mux->fmt_ctx) {
        return 0;
    }
    if (!mux->started || mux->stopped) {
        return 0;
    }
    int ret = av_write_trailer(mux->fmt_ctx);
    if (mux->fmt_ctx->pb) {
        avio_flush(mux->fmt_ctx->pb);
    }
    mux->stopped = 1;
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_write_trailer failed", ret);
        return ret;
    }
    return 0;
}

typedef int (*WdIoReadFn)(void *opaque, uint8_t *buf, int buf_size);

typedef void (*WdPcmCallback)(
    void *userdata,
    const uint8_t *pcm_bytes,
    size_t byte_len,
    int64_t pts_us,
    int sample_rate,
    int channels
);

enum WdCodecKind {
    WD_CODEC_UNKNOWN = 0,
    WD_CODEC_AAC = 1,
    WD_CODEC_MP3 = 2,
    WD_CODEC_VORBIS = 3,
    WD_CODEC_OPUS = 4,
    WD_CODEC_FLAC = 5,
    WD_CODEC_PCM_S16LE = 6,
    WD_CODEC_PCM_F32LE = 7
};

static int codec_id_to_kind(enum AVCodecID codec_id) {
    switch (codec_id) {
        case AV_CODEC_ID_AAC:
            return WD_CODEC_AAC;
        case AV_CODEC_ID_MP3:
            return WD_CODEC_MP3;
        case AV_CODEC_ID_VORBIS:
            return WD_CODEC_VORBIS;
        case AV_CODEC_ID_OPUS:
            return WD_CODEC_OPUS;
        case AV_CODEC_ID_FLAC:
            return WD_CODEC_FLAC;
        case AV_CODEC_ID_PCM_S16LE:
            return WD_CODEC_PCM_S16LE;
        case AV_CODEC_ID_PCM_F32LE:
            return WD_CODEC_PCM_F32LE;
        default:
            return WD_CODEC_UNKNOWN;
    }
}

static enum AVCodecID codec_kind_to_id(int kind) {
    switch (kind) {
        case WD_CODEC_AAC:
            return AV_CODEC_ID_AAC;
        case WD_CODEC_MP3:
            return AV_CODEC_ID_MP3;
        case WD_CODEC_VORBIS:
            return AV_CODEC_ID_VORBIS;
        case WD_CODEC_OPUS:
            return AV_CODEC_ID_OPUS;
        case WD_CODEC_FLAC:
            return AV_CODEC_ID_FLAC;
        case WD_CODEC_PCM_S16LE:
            return AV_CODEC_ID_PCM_S16LE;
        case WD_CODEC_PCM_F32LE:
            return AV_CODEC_ID_PCM_F32LE;
        default:
            return AV_CODEC_ID_NONE;
    }
}

typedef struct WdTrackInfo {
    int codec_kind;
    int is_audio;
    int sample_rate;
    int channels;
    int bit_rate;
    int64_t duration_us;
    int max_input_size;
    const uint8_t *extradata;
    size_t extradata_len;
} WdTrackInfo;

typedef struct WdExtractedPacket {
    int track_index;
    const uint8_t *data;
    size_t len;
    int64_t pts_us;
    int64_t duration_us;
    int is_sync;
} WdExtractedPacket;

typedef struct WdExtractor {
    AVFormatContext *fmt_ctx;
    AVIOContext *avio_ctx;
    AVPacket *pkt;
} WdExtractor;

void wd_extractor_destroy(WdExtractor *ext) {
    if (!ext) {
        return;
    }
    if (ext->pkt) {
        av_packet_free(&ext->pkt);
    }
    if (ext->fmt_ctx) {
        avformat_close_input(&ext->fmt_ctx);
    }
    if (ext->avio_ctx) {
        av_freep(&ext->avio_ctx->buffer);
        avio_context_free(&ext->avio_ctx);
    }
    free(ext);
}

WdExtractor *wd_extractor_open(
    WdIoReadFn read_fn,
    WdIoSeekFn seek_fn,
    void *io_opaque,
    char *err_buf,
    size_t err_cap
) {
    av_log_set_level(AV_LOG_ERROR);

    if (!read_fn) {
        write_err(err_buf, err_cap, "invalid extractor arguments", 0);
        return NULL;
    }

    WdExtractor *ext = (WdExtractor *)calloc(1, sizeof(WdExtractor));
    if (!ext) {
        write_err(err_buf, err_cap, "out of memory allocating WdExtractor", 0);
        return NULL;
    }

    ext->fmt_ctx = avformat_alloc_context();
    if (!ext->fmt_ctx) {
        write_err(err_buf, err_cap, "avformat_alloc_context failed", 0);
        wd_extractor_destroy(ext);
        return NULL;
    }

    const int avio_buf_size = 32768;
    unsigned char *avio_buf = (unsigned char *)av_malloc((size_t)avio_buf_size);
    if (!avio_buf) {
        write_err(err_buf, err_cap, "out of memory allocating extractor AVIO buffer", 0);
        wd_extractor_destroy(ext);
        return NULL;
    }

    ext->avio_ctx = avio_alloc_context(
        avio_buf,
        avio_buf_size,
        0,
        io_opaque,
        read_fn,
        NULL,
        seek_fn
    );
    if (!ext->avio_ctx) {
        av_free(avio_buf);
        write_err(err_buf, err_cap, "avio_alloc_context failed", 0);
        wd_extractor_destroy(ext);
        return NULL;
    }
    ext->avio_ctx->seekable = seek_fn ? AVIO_SEEKABLE_NORMAL : 0;

    ext->fmt_ctx->pb = ext->avio_ctx;
    ext->fmt_ctx->flags |= AVFMT_FLAG_CUSTOM_IO;

    int ret = avformat_open_input(&ext->fmt_ctx, NULL, NULL, NULL);
    if (ret < 0) {
        write_err(err_buf, err_cap, "avformat_open_input failed", ret);
        wd_extractor_destroy(ext);
        return NULL;
    }

    ret = avformat_find_stream_info(ext->fmt_ctx, NULL);
    if (ret < 0) {
        write_err(err_buf, err_cap, "avformat_find_stream_info failed", ret);
        wd_extractor_destroy(ext);
        return NULL;
    }

    ext->pkt = av_packet_alloc();
    if (!ext->pkt) {
        write_err(err_buf, err_cap, "av_packet_alloc failed", 0);
        wd_extractor_destroy(ext);
        return NULL;
    }

    return ext;
}

int wd_extractor_track_count(const WdExtractor *ext) {
    if (!ext || !ext->fmt_ctx) {
        return 0;
    }
    return (int)ext->fmt_ctx->nb_streams;
}

int wd_extractor_track_info(const WdExtractor *ext, int track_index, WdTrackInfo *out) {
    if (!ext || !ext->fmt_ctx || !out) {
        return -1;
    }
    if (track_index < 0 || (unsigned int)track_index >= ext->fmt_ctx->nb_streams) {
        return -1;
    }
    memset(out, 0, sizeof(*out));
    const AVStream *st = ext->fmt_ctx->streams[track_index];
    const AVCodecParameters *par = st->codecpar;
    out->codec_kind = codec_id_to_kind(par->codec_id);
    out->is_audio = par->codec_type == AVMEDIA_TYPE_AUDIO ? 1 : 0;
    out->sample_rate = par->sample_rate;
    out->channels = par->ch_layout.nb_channels;
    out->bit_rate = par->bit_rate > 0 && par->bit_rate <= INT_MAX ? (int)par->bit_rate : 0;

    AVRational us_tb = {1, 1000000};
    int64_t duration_us = 0;
    if (st->duration != AV_NOPTS_VALUE && st->duration > 0 && st->time_base.den > 0) {
        duration_us = av_rescale_q(st->duration, st->time_base, us_tb);
    } else if (ext->fmt_ctx->duration != AV_NOPTS_VALUE && ext->fmt_ctx->duration > 0) {
        duration_us = av_rescale_q(ext->fmt_ctx->duration, AV_TIME_BASE_Q, us_tb);
    }
    out->duration_us = duration_us > 0 ? duration_us : 0;

    int frame_samples = par->frame_size > 0 ? par->frame_size : 1024;
    int ch = out->channels > 0 ? out->channels : 2;
    int computed_max = frame_samples * ch * 4;
    out->max_input_size = computed_max > 65536 ? computed_max : 65536;

    if (par->extradata && par->extradata_size > 0) {
        out->extradata = par->extradata;
        out->extradata_len = (size_t)par->extradata_size;
    }
    return 0;
}

int wd_extractor_read_packet(
    WdExtractor *ext,
    WdExtractedPacket *out,
    char *err_buf,
    size_t err_cap
) {
    if (!ext || !ext->fmt_ctx || !ext->pkt || !out) {
        write_err(err_buf, err_cap, "invalid extractor state", 0);
        return -1;
    }
    av_packet_unref(ext->pkt);
    int ret = av_read_frame(ext->fmt_ctx, ext->pkt);
    if (ret == AVERROR_EOF) {
        return 0;
    }
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_read_frame failed", ret);
        return ret;
    }
    int track_index = ext->pkt->stream_index;
    if (track_index < 0 || (unsigned int)track_index >= ext->fmt_ctx->nb_streams) {
        av_packet_unref(ext->pkt);
        write_err(err_buf, err_cap, "invalid packet stream index", 0);
        return -1;
    }
    const AVStream *st = ext->fmt_ctx->streams[track_index];
    AVRational us_tb = {1, 1000000};
    int64_t raw_ts = ext->pkt->pts != AV_NOPTS_VALUE
        ? ext->pkt->pts
        : (ext->pkt->dts != AV_NOPTS_VALUE ? ext->pkt->dts : 0);
    int64_t pts_us = st->time_base.den > 0 ? av_rescale_q(raw_ts, st->time_base, us_tb) : 0;
    if (pts_us < 0) {
        pts_us = 0;
    }
    int64_t dur_us = (ext->pkt->duration > 0 && st->time_base.den > 0)
        ? av_rescale_q(ext->pkt->duration, st->time_base, us_tb)
        : 0;
    out->track_index = track_index;
    out->data = ext->pkt->data;
    out->len = ext->pkt->size > 0 ? (size_t)ext->pkt->size : 0;
    out->pts_us = pts_us;
    out->duration_us = dur_us;
    out->is_sync = (ext->pkt->flags & AV_PKT_FLAG_KEY) ? 1 : 0;
    return 1;
}

int wd_extractor_seek(
    WdExtractor *ext,
    int stream_index,
    int64_t time_us,
    int mode,
    char *err_buf,
    size_t err_cap
) {
    if (!ext || !ext->fmt_ctx) {
        write_err(err_buf, err_cap, "invalid extractor state", 0);
        return -1;
    }
    if (time_us < 0) {
        time_us = 0;
    }
    av_packet_unref(ext->pkt);
    AVRational us_tb = {1, 1000000};
    int target_stream = -1;
    int64_t target_ts = av_rescale_q(time_us, us_tb, AV_TIME_BASE_Q);
    if (stream_index >= 0 && (unsigned int)stream_index < ext->fmt_ctx->nb_streams) {
        const AVStream *st = ext->fmt_ctx->streams[stream_index];
        if (st->time_base.den > 0) {
            target_stream = stream_index;
            target_ts = av_rescale_q(time_us, us_tb, st->time_base);
        }
    }

    int ret;
    if (mode == 1) {
        ret = av_seek_frame(ext->fmt_ctx, target_stream, target_ts, 0);
    } else if (mode == 2) {
        ret = avformat_seek_file(ext->fmt_ctx, target_stream, INT64_MIN, target_ts, INT64_MAX, 0);
        if (ret < 0) {
            ret = av_seek_frame(ext->fmt_ctx, target_stream, target_ts, AVSEEK_FLAG_BACKWARD);
        }
    } else {
        ret = av_seek_frame(ext->fmt_ctx, target_stream, target_ts, AVSEEK_FLAG_BACKWARD);
    }
    if (ret < 0) {
        write_err(err_buf, err_cap, "av_seek_frame failed", ret);
        return ret;
    }
    avformat_flush(ext->fmt_ctx);
    return 0;
}

typedef struct WdAudioDecoder {
    AVCodecContext *ctx;
    SwrContext *swr;
    AVFrame *frame;
    AVPacket *pkt;
    uint8_t *pcm_buf;
    size_t pcm_buf_cap;
    int swr_in_fmt;
    int swr_in_rate;
    int swr_in_channels;
} WdAudioDecoder;

void wd_audio_decoder_destroy(WdAudioDecoder *dec) {
    if (!dec) {
        return;
    }
    if (dec->swr) {
        swr_free(&dec->swr);
    }
    if (dec->frame) {
        av_frame_free(&dec->frame);
    }
    if (dec->pkt) {
        av_packet_free(&dec->pkt);
    }
    if (dec->ctx) {
        avcodec_free_context(&dec->ctx);
    }
    free(dec->pcm_buf);
    free(dec);
}

WdAudioDecoder *wd_audio_decoder_create(
    int codec_kind,
    int sample_rate,
    int channels,
    const uint8_t *csd0,
    size_t csd0_len,
    char *err_buf,
    size_t err_cap
) {
    av_log_set_level(AV_LOG_ERROR);

    enum AVCodecID codec_id = codec_kind_to_id(codec_kind);
    if (codec_id == AV_CODEC_ID_NONE) {
        write_err(err_buf, err_cap, "unsupported audio decoder codec", 0);
        return NULL;
    }

    const AVCodec *codec = avcodec_find_decoder(codec_id);
    if (!codec) {
        write_err(err_buf, err_cap, "audio decoder not compiled into FFmpeg", 0);
        return NULL;
    }

    if (csd0 && csd0_len > (size_t)(INT_MAX - AV_INPUT_BUFFER_PADDING_SIZE)) {
        write_err(err_buf, err_cap, "decoder extradata exceeds maximum size", 0);
        return NULL;
    }

    WdAudioDecoder *dec = (WdAudioDecoder *)calloc(1, sizeof(WdAudioDecoder));
    if (!dec) {
        write_err(err_buf, err_cap, "out of memory allocating WdAudioDecoder", 0);
        return NULL;
    }
    dec->swr_in_fmt = AV_SAMPLE_FMT_NONE;

    dec->ctx = avcodec_alloc_context3(codec);
    if (!dec->ctx) {
        write_err(err_buf, err_cap, "avcodec_alloc_context3 failed", 0);
        wd_audio_decoder_destroy(dec);
        return NULL;
    }

    if (sample_rate > 0) {
        dec->ctx->sample_rate = sample_rate;
    }
    if (channels > 0) {
        av_channel_layout_default(&dec->ctx->ch_layout, channels);
    }
    dec->ctx->pkt_timebase = (AVRational){1, 1000000};

    if (csd0 && csd0_len > 0) {
        uint8_t *extra = (uint8_t *)av_mallocz(csd0_len + AV_INPUT_BUFFER_PADDING_SIZE);
        if (!extra) {
            write_err(err_buf, err_cap, "out of memory allocating decoder extradata", 0);
            wd_audio_decoder_destroy(dec);
            return NULL;
        }
        memcpy(extra, csd0, csd0_len);
        dec->ctx->extradata = extra;
        dec->ctx->extradata_size = (int)csd0_len;
    }

    int ret = avcodec_open2(dec->ctx, codec, NULL);
    if (ret < 0) {
        write_err(err_buf, err_cap, "avcodec_open2(decoder) failed", ret);
        wd_audio_decoder_destroy(dec);
        return NULL;
    }

    dec->frame = av_frame_alloc();
    dec->pkt = av_packet_alloc();
    if (!dec->frame || !dec->pkt) {
        write_err(err_buf, err_cap, "av_frame_alloc/av_packet_alloc failed", 0);
        wd_audio_decoder_destroy(dec);
        return NULL;
    }

    return dec;
}

static int ensure_decoder_swr(WdAudioDecoder *dec, const AVFrame *frame, char *err_buf, size_t err_cap) {
    int in_fmt = frame->format;
    int in_rate = frame->sample_rate > 0 ? frame->sample_rate : dec->ctx->sample_rate;
    int in_channels = frame->ch_layout.nb_channels > 0
        ? frame->ch_layout.nb_channels
        : dec->ctx->ch_layout.nb_channels;
    if (in_rate <= 0 || in_channels <= 0) {
        write_err(err_buf, err_cap, "decoded audio frame has invalid rate or channels", 0);
        return AVERROR(EINVAL);
    }
    if (dec->swr
        && dec->swr_in_fmt == in_fmt
        && dec->swr_in_rate == in_rate
        && dec->swr_in_channels == in_channels) {
        return 0;
    }
    if (dec->swr) {
        swr_free(&dec->swr);
    }
    AVChannelLayout out_layout;
    av_channel_layout_default(&out_layout, in_channels);
    int ret = swr_alloc_set_opts2(
        &dec->swr,
        &out_layout,
        AV_SAMPLE_FMT_S16,
        in_rate,
        &frame->ch_layout,
        (enum AVSampleFormat)in_fmt,
        in_rate,
        0,
        NULL
    );
    av_channel_layout_uninit(&out_layout);
    if (ret < 0 || !dec->swr) {
        write_err(err_buf, err_cap, "swr_alloc_set_opts2(decoder) failed", ret);
        return ret < 0 ? ret : AVERROR(ENOMEM);
    }
    ret = swr_init(dec->swr);
    if (ret < 0) {
        swr_free(&dec->swr);
        write_err(err_buf, err_cap, "swr_init(decoder) failed", ret);
        return ret;
    }
    dec->swr_in_fmt = in_fmt;
    dec->swr_in_rate = in_rate;
    dec->swr_in_channels = in_channels;
    return 0;
}

int wd_audio_decoder_decode(
    WdAudioDecoder *dec,
    const uint8_t *data,
    size_t len,
    int64_t pts_us,
    WdPcmCallback cb,
    void *userdata,
    char *err_buf,
    size_t err_cap
) {
    if (!dec || !dec->ctx || !dec->frame || !dec->pkt) {
        write_err(err_buf, err_cap, "null audio decoder", 0);
        return -1;
    }

    int ret;
    if (!data) {
        ret = avcodec_send_packet(dec->ctx, NULL);
        if (ret < 0 && ret != AVERROR_EOF) {
            write_err(err_buf, err_cap, "avcodec_send_packet(NULL) failed", ret);
            return ret;
        }
    } else if (len > 0) {
        if (len > (size_t)INT_MAX) {
            write_err(err_buf, err_cap, "decoder input exceeds INT_MAX", 0);
            return AVERROR(EINVAL);
        }
        ret = av_new_packet(dec->pkt, (int)len);
        if (ret < 0) {
            write_err(err_buf, err_cap, "av_new_packet(decoder) failed", ret);
            return ret;
        }
        memcpy(dec->pkt->data, data, len);
        dec->pkt->pts = pts_us;
        dec->pkt->dts = pts_us;
        ret = avcodec_send_packet(dec->ctx, dec->pkt);
        av_packet_unref(dec->pkt);
        if (ret < 0 && ret != AVERROR(EAGAIN)) {
            write_err(err_buf, err_cap, "avcodec_send_packet failed", ret);
            return ret;
        }
    }

    for (;;) {
        ret = avcodec_receive_frame(dec->ctx, dec->frame);
        if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
            return 0;
        }
        if (ret < 0) {
            write_err(err_buf, err_cap, "avcodec_receive_frame failed", ret);
            return ret;
        }

        ret = ensure_decoder_swr(dec, dec->frame, err_buf, err_cap);
        if (ret < 0) {
            av_frame_unref(dec->frame);
            return ret;
        }

        int out_channels = dec->swr_in_channels;
        int out_rate = dec->swr_in_rate;
        int max_out_samples = swr_get_out_samples(dec->swr, dec->frame->nb_samples);
        if (max_out_samples < dec->frame->nb_samples) {
            max_out_samples = dec->frame->nb_samples;
        }
        if (max_out_samples <= 0) {
            av_frame_unref(dec->frame);
            continue;
        }
        size_t frame_bytes = (size_t)out_channels * sizeof(int16_t);
        if ((size_t)max_out_samples > SIZE_MAX / frame_bytes) {
            av_frame_unref(dec->frame);
            write_err(err_buf, err_cap, "decoded PCM buffer size overflow", 0);
            return AVERROR(ENOMEM);
        }
        size_t needed_bytes = (size_t)max_out_samples * frame_bytes;
        if (needed_bytes > dec->pcm_buf_cap) {
            uint8_t *grown = (uint8_t *)realloc(dec->pcm_buf, needed_bytes);
            if (!grown) {
                av_frame_unref(dec->frame);
                write_err(err_buf, err_cap, "out of memory growing decoder PCM buffer", 0);
                return AVERROR(ENOMEM);
            }
            dec->pcm_buf = grown;
            dec->pcm_buf_cap = needed_bytes;
        }

        uint8_t *out_planes[1];
        out_planes[0] = dec->pcm_buf;
        int converted = swr_convert(
            dec->swr,
            out_planes,
            max_out_samples,
            (const uint8_t *const *)dec->frame->extended_data,
            dec->frame->nb_samples
        );
        int64_t frame_pts = dec->frame->best_effort_timestamp != AV_NOPTS_VALUE
            ? dec->frame->best_effort_timestamp
            : pts_us;
        if (frame_pts < 0) {
            frame_pts = 0;
        }
        av_frame_unref(dec->frame);

        if (converted < 0) {
            write_err(err_buf, err_cap, "swr_convert(decoder) failed", converted);
            return converted;
        }
        if (converted > 0 && cb) {
            size_t out_bytes = (size_t)converted * frame_bytes;
            cb(userdata, dec->pcm_buf, out_bytes, frame_pts, out_rate, out_channels);
        }
    }
}

void wd_audio_decoder_flush_buffers(WdAudioDecoder *dec) {
    if (!dec) {
        return;
    }
    if (dec->ctx) {
        avcodec_flush_buffers(dec->ctx);
    }
    if (dec->swr) {
        swr_free(&dec->swr);
        dec->swr_in_fmt = AV_SAMPLE_FMT_NONE;
        dec->swr_in_rate = 0;
        dec->swr_in_channels = 0;
    }
}

typedef struct WdVideoDecoder {
    AVCodecContext *ctx;
    AVPacket *pkt;
    int software_threads;
    int chip_refused;
} WdVideoDecoder;

typedef struct WdVideoFrameInfo {
    const uint8_t *planes[3];
    int linesize[3];
    int width;
    int height;
    int bit_depth;
    int full_range;
    int matrix;
    int on_chip;
    int key;
    int64_t pts_us;
} WdVideoFrameInfo;

static enum AVCodecID video_kind_to_id(int hevc) {
    return hevc ? AV_CODEC_ID_HEVC : AV_CODEC_ID_H264;
}

int wd_video_decoder_available(int hevc) {
    return avcodec_find_decoder(video_kind_to_id(hevc)) != NULL;
}

#ifdef _WIN32

#define RELEASE(object)                                      \
    do {                                                     \
        if (object) {                                        \
            IUnknown_Release((IUnknown *)(object));          \
            (object) = NULL;                                 \
        }                                                    \
    } while (0)

#define SPARE_PICTURES 4

typedef struct WdChipScaler {
    ID3D11VideoDevice *video_device;
    ID3D11VideoContext1 *video_context;
    ID3D11VideoProcessorEnumerator *enumerator;
    ID3D11VideoProcessor *processor;
    ID3D11Texture2D *target;
    ID3D11Texture2D *spare[SPARE_PICTURES];
    ID3D11VideoProcessorOutputView *output;
    int source_width;
    int source_height;
    int width;
    int height;
} WdChipScaler;

static void forget_sizes(WdChipScaler *scaler) {
    RELEASE(scaler->output);
    for (int i = 0; i < SPARE_PICTURES; i++) {
        RELEASE(scaler->spare[i]);
    }
    RELEASE(scaler->target);
    RELEASE(scaler->processor);
    RELEASE(scaler->enumerator);
    scaler->width = scaler->height = 0;
}

static void free_scaler(AVHWDeviceContext *hw) {
    timeEndPeriod(1);
    WdChipScaler *scaler = (WdChipScaler *)hw->user_opaque;
    forget_sizes(scaler);
    RELEASE(scaler->video_context);
    RELEASE(scaler->video_device);
    free(scaler);
}

static AVBufferRef *open_chip(void) {
    AVBufferRef *ref = av_hwdevice_ctx_alloc(AV_HWDEVICE_TYPE_D3D11VA);
    WdChipScaler *scaler = (WdChipScaler *)calloc(1, sizeof(WdChipScaler));
    if (!ref || !scaler) {
        av_buffer_unref(&ref);
        free(scaler);
        return NULL;
    }
    AVHWDeviceContext *hw = (AVHWDeviceContext *)ref->data;
    AVD3D11VADeviceContext *d3d = (AVD3D11VADeviceContext *)hw->hwctx;
    hw->user_opaque = scaler;
    hw->free = free_scaler;
    timeBeginPeriod(1);

    ID3D11DeviceContext *context = NULL;
    ID3D11Multithread *multithread = NULL;
    HRESULT hr = D3D11CreateDevice(
        NULL, D3D_DRIVER_TYPE_HARDWARE, NULL,
        D3D11_CREATE_DEVICE_VIDEO_SUPPORT, NULL, 0,
        D3D11_SDK_VERSION, &d3d->device, NULL, &context
    );
    if (SUCCEEDED(hr)) {
        hr = ID3D11DeviceContext_QueryInterface(
            context, &IID_ID3D11Multithread, (void **)&multithread
        );
    }
    if (SUCCEEDED(hr)) {
        ID3D11Multithread_SetMultithreadProtected(multithread, TRUE);
        hr = ID3D11DeviceContext_QueryInterface(
            context, &IID_ID3D11VideoContext1, (void **)&scaler->video_context
        );
    }
    if (SUCCEEDED(hr)) {
        hr = ID3D11Device_QueryInterface(
            d3d->device, &IID_ID3D11VideoDevice, (void **)&scaler->video_device
        );
    }
    RELEASE(multithread);
    RELEASE(context);
    if (FAILED(hr) || av_hwdevice_ctx_init(ref) < 0) {
        av_buffer_unref(&ref);
        return NULL;
    }
    return ref;
}

static enum AVPixelFormat choose_format(AVCodecContext *ctx, const enum AVPixelFormat *offered) {
    WdVideoDecoder *dec = (WdVideoDecoder *)ctx->opaque;
    enum AVPixelFormat last = offered[0];
    for (; *offered != AV_PIX_FMT_NONE; offered++) {
        if (*offered == AV_PIX_FMT_D3D11) {
            return *offered;
        }
        last = *offered;
    }
    dec->chip_refused = 1;
    return last;
}

static HRESULT remember_sizes(
    WdChipScaler *scaler,
    ID3D11Device *device,
    int source_width,
    int source_height,
    int width,
    int height
) {
    if (scaler->source_width == source_width && scaler->source_height == source_height
        && scaler->width == width && scaler->height == height) {
        return S_OK;
    }
    forget_sizes(scaler);
    D3D11_VIDEO_PROCESSOR_CONTENT_DESC content = {
        .InputFrameFormat = D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
        .InputFrameRate = {30, 1},
        .InputWidth = source_width,
        .InputHeight = source_height,
        .OutputFrameRate = {30, 1},
        .OutputWidth = width,
        .OutputHeight = height,
        .Usage = D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
    };
    D3D11_TEXTURE2D_DESC picture = {
        .Width = width,
        .Height = height,
        .MipLevels = 1,
        .ArraySize = 1,
        .Format = DXGI_FORMAT_R8G8B8A8_UNORM,
        .SampleDesc = {1, 0},
        .Usage = D3D11_USAGE_DEFAULT,
        .BindFlags = D3D11_BIND_RENDER_TARGET,
    };
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC view = {
        .ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2D,
    };
    HRESULT hr = ID3D11VideoDevice_CreateVideoProcessorEnumerator(
        scaler->video_device, &content, &scaler->enumerator
    );
    if (SUCCEEDED(hr)) {
        hr = ID3D11VideoDevice_CreateVideoProcessor(
            scaler->video_device, scaler->enumerator, 0, &scaler->processor
        );
    }
    if (SUCCEEDED(hr)) {
        hr = ID3D11Device_CreateTexture2D(device, &picture, NULL, &scaler->target);
    }
    if (SUCCEEDED(hr)) {
        hr = ID3D11VideoDevice_CreateVideoProcessorOutputView(
            scaler->video_device, (ID3D11Resource *)scaler->target, scaler->enumerator, &view,
            &scaler->output
        );
    }
    if (SUCCEEDED(hr)) {
        scaler->source_width = source_width;
        scaler->source_height = source_height;
        scaler->width = width;
        scaler->height = height;
    }
    return hr;
}

static HRESULT draw_middle(
    WdChipScaler *scaler,
    const AVFrame *frame,
    int kept_width,
    int kept_height
) {
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC view = {
        .ViewDimension = D3D11_VPIV_DIMENSION_TEXTURE2D,
        .Texture2D = {.ArraySlice = (UINT)(intptr_t)frame->data[1]},
    };
    D3D11_VIDEO_PROCESSOR_STREAM stream = {.Enable = TRUE};
    HRESULT hr = ID3D11VideoDevice_CreateVideoProcessorInputView(
        scaler->video_device, (ID3D11Resource *)frame->data[0], scaler->enumerator, &view,
        &stream.pInputSurface
    );
    if (FAILED(hr)) {
        return hr;
    }
    const LONG left = (frame->width - kept_width) / 4 * 2;
    const LONG top = (frame->height - kept_height) / 4 * 2;
    const RECT source = {left, top, left + kept_width, top + kept_height};
    const RECT target = {0, 0, scaler->width, scaler->height};
    const int full_range = frame->color_range == AVCOL_RANGE_JPEG;
    const int standard_definition = frame->colorspace == AVCOL_SPC_BT470BG
        || frame->colorspace == AVCOL_SPC_SMPTE170M
        || (frame->colorspace == AVCOL_SPC_UNSPECIFIED && frame->height < 720);
    DXGI_COLOR_SPACE_TYPE input = full_range ? DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709
                                             : DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709;
    DXGI_COLOR_SPACE_TYPE output = DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709;
    if (frame->colorspace == AVCOL_SPC_BT2020_NCL) {
        input = full_range ? DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P2020
                           : DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P2020;
        output = DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P2020;
    } else if (standard_definition) {
        input = full_range ? DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P601
                           : DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601;
    }
    ID3D11VideoContext1 *context = scaler->video_context;
    ID3D11VideoProcessor *processor = scaler->processor;
    ID3D11VideoContext1_VideoProcessorSetStreamSourceRect(context, processor, 0, TRUE, &source);
    ID3D11VideoContext1_VideoProcessorSetStreamDestRect(context, processor, 0, TRUE, &target);
    ID3D11VideoContext1_VideoProcessorSetOutputTargetRect(context, processor, TRUE, &target);
    ID3D11VideoContext1_VideoProcessorSetStreamAutoProcessingMode(context, processor, 0, FALSE);
    ID3D11VideoContext1_VideoProcessorSetStreamColorSpace1(context, processor, 0, input);
    ID3D11VideoContext1_VideoProcessorSetOutputColorSpace1(context, processor, output);
    hr = ID3D11VideoContext1_VideoProcessorBlt(
        context, processor, scaler->output, 0, 1, &stream
    );
    RELEASE(stream.pInputSurface);
    return hr;
}

typedef struct WdChipPicture {
    AVBufferRef *device;
    ID3D11Texture2D *staging;
    int width;
    int height;
} WdChipPicture;

static HRESULT take_staging(
    WdChipScaler *scaler,
    ID3D11Device *device,
    ID3D11Texture2D **staging
) {
    for (int i = 0; i < SPARE_PICTURES; i++) {
        if (scaler->spare[i]) {
            *staging = scaler->spare[i];
            scaler->spare[i] = NULL;
            return S_OK;
        }
    }
    D3D11_TEXTURE2D_DESC readable;
    ID3D11Texture2D_GetDesc(scaler->target, &readable);
    readable.Usage = D3D11_USAGE_STAGING;
    readable.BindFlags = 0;
    readable.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    return ID3D11Device_CreateTexture2D(device, &readable, NULL, staging);
}

void wd_chip_picture_free(WdChipPicture *picture) {
    AVHWDeviceContext *hw = (AVHWDeviceContext *)picture->device->data;
    AVD3D11VADeviceContext *d3d = (AVD3D11VADeviceContext *)hw->hwctx;
    WdChipScaler *scaler = (WdChipScaler *)hw->user_opaque;
    d3d->lock(d3d->lock_ctx);
    if (picture->width == scaler->width && picture->height == scaler->height) {
        for (int i = 0; i < SPARE_PICTURES && picture->staging; i++) {
            if (!scaler->spare[i]) {
                scaler->spare[i] = picture->staging;
                picture->staging = NULL;
            }
        }
    }
    RELEASE(picture->staging);
    d3d->unlock(d3d->lock_ctx);
    av_buffer_unref(&picture->device);
    free(picture);
}

WdChipPicture *wd_video_frame_start_scaling(
    const AVFrame *frame,
    int kept_width,
    int kept_height,
    int width,
    int height,
    char *err_buf,
    size_t err_cap
) {
    AVHWFramesContext *frames = (AVHWFramesContext *)frame->hw_frames_ctx->data;
    AVD3D11VADeviceContext *d3d = (AVD3D11VADeviceContext *)frames->device_ctx->hwctx;
    WdChipScaler *scaler = (WdChipScaler *)frames->device_ctx->user_opaque;
    WdChipPicture *picture = (WdChipPicture *)calloc(1, sizeof(WdChipPicture));
    AVBufferRef *device = av_buffer_ref(frames->device_ref);
    if (!picture || !device) {
        free(picture);
        av_buffer_unref(&device);
        write_err(err_buf, err_cap, "out of memory scaling video", 0);
        return NULL;
    }
    picture->device = device;
    picture->width = width;
    picture->height = height;
    d3d->lock(d3d->lock_ctx);
    HRESULT hr = remember_sizes(
        scaler, d3d->device, frame->width, frame->height, width, height
    );
    if (SUCCEEDED(hr)) {
        hr = take_staging(scaler, d3d->device, &picture->staging);
    }
    if (SUCCEEDED(hr)) {
        hr = draw_middle(scaler, frame, kept_width, kept_height);
    }
    if (SUCCEEDED(hr)) {
        ID3D11DeviceContext_CopyResource(
            d3d->device_context, (ID3D11Resource *)picture->staging,
            (ID3D11Resource *)scaler->target
        );
        ID3D11DeviceContext_Flush(d3d->device_context);
    }
    d3d->unlock(d3d->lock_ctx);
    if (FAILED(hr)) {
        wd_chip_picture_free(picture);
        snprintf(err_buf, err_cap, "scaling video on the graphics chip failed: 0x%08lx", hr);
        return NULL;
    }
    return picture;
}

int wd_chip_picture_read(const WdChipPicture *picture, uint8_t *rgba, char *err_buf, size_t err_cap) {
    AVHWDeviceContext *hw = (AVHWDeviceContext *)picture->device->data;
    AVD3D11VADeviceContext *d3d = (AVD3D11VADeviceContext *)hw->hwctx;
    D3D11_MAPPED_SUBRESOURCE mapped;
    HRESULT hr = ID3D11DeviceContext_Map(
        d3d->device_context, (ID3D11Resource *)picture->staging, 0, D3D11_MAP_READ, 0, &mapped
    );
    if (FAILED(hr)) {
        snprintf(err_buf, err_cap, "reading video from the graphics chip failed: 0x%08lx", hr);
        return AVERROR_EXTERNAL;
    }
    const size_t row_bytes = (size_t)picture->width * 4;
    for (int row = 0; row < picture->height; row++) {
        memcpy(
            rgba + row * row_bytes,
            (const uint8_t *)mapped.pData + (size_t)row * mapped.RowPitch,
            row_bytes
        );
    }
    ID3D11DeviceContext_Unmap(d3d->device_context, (ID3D11Resource *)picture->staging, 0);
    return 0;
}

#endif

static int open_context(WdVideoDecoder *dec, const AVCodec *codec, const uint8_t *csd, int csd_len) {
    dec->ctx = avcodec_alloc_context3(codec);
    if (!dec->ctx) {
        return AVERROR(ENOMEM);
    }
    dec->ctx->pkt_timebase = (AVRational){1, 1000000};
    dec->ctx->thread_count = dec->software_threads;
#ifdef _WIN32
    if (!dec->chip_refused) {
        dec->ctx->hw_device_ctx = open_chip();
    }
    if (dec->ctx->hw_device_ctx) {
        const int frames_held_by_the_app = 10;
        dec->ctx->thread_count = 1;
        dec->ctx->extra_hw_frames = frames_held_by_the_app;
        dec->ctx->opaque = dec;
        dec->ctx->get_format = choose_format;
    }
#endif
    if (csd_len > 0) {
        dec->ctx->extradata = (uint8_t *)av_mallocz(csd_len + AV_INPUT_BUFFER_PADDING_SIZE);
        if (!dec->ctx->extradata) {
            return AVERROR(ENOMEM);
        }
        memcpy(dec->ctx->extradata, csd, csd_len);
        dec->ctx->extradata_size = csd_len;
    }
    return avcodec_open2(dec->ctx, codec, NULL);
}

void wd_video_decoder_destroy(WdVideoDecoder *dec) {
    if (!dec) {
        return;
    }
    av_packet_free(&dec->pkt);
    avcodec_free_context(&dec->ctx);
    free(dec);
}

WdVideoDecoder *wd_video_decoder_create(
    int hevc,
    int threads,
    const uint8_t *csd,
    size_t csd_len,
    char *err_buf,
    size_t err_cap
) {
    av_log_set_level(AV_LOG_ERROR);

    const AVCodec *codec = avcodec_find_decoder(video_kind_to_id(hevc));
    if (!codec) {
        write_err(err_buf, err_cap, "video decoder not compiled into FFmpeg", 0);
        return NULL;
    }
    if (csd_len > (size_t)(INT_MAX - AV_INPUT_BUFFER_PADDING_SIZE)) {
        write_err(err_buf, err_cap, "decoder extradata exceeds maximum size", 0);
        return NULL;
    }

    WdVideoDecoder *dec = (WdVideoDecoder *)calloc(1, sizeof(WdVideoDecoder));
    if (!dec) {
        write_err(err_buf, err_cap, "out of memory allocating WdVideoDecoder", 0);
        return NULL;
    }
    dec->software_threads = threads;
    dec->pkt = av_packet_alloc();
    if (!dec->pkt) {
        write_err(err_buf, err_cap, "out of memory allocating video packet", 0);
        wd_video_decoder_destroy(dec);
        return NULL;
    }
    int ret = open_context(dec, codec, csd, (int)csd_len);
    if (ret < 0) {
        write_err(err_buf, err_cap, "opening the video decoder failed", ret);
        wd_video_decoder_destroy(dec);
        return NULL;
    }
    return dec;
}

int wd_video_decoder_chip_gone(const WdVideoDecoder *dec) {
#ifdef _WIN32
    if (!dec->ctx->hw_device_ctx) {
        return 0;
    }
    if (dec->chip_refused) {
        return 1;
    }
    const AVHWDeviceContext *hw = (const AVHWDeviceContext *)dec->ctx->hw_device_ctx->data;
    const AVD3D11VADeviceContext *d3d = (const AVD3D11VADeviceContext *)hw->hwctx;
    return FAILED(ID3D11Device_GetDeviceRemovedReason(d3d->device));
#else
    (void)dec;
    return 0;
#endif
}

void wd_video_decoder_pretend_chip_gone(WdVideoDecoder *dec) {
    dec->chip_refused = 1;
}

int wd_video_decoder_reopen_in_software(WdVideoDecoder *dec, char *err_buf, size_t err_cap) {
    AVCodecContext *lost = dec->ctx;
    dec->chip_refused = 1;
    int ret = open_context(dec, lost->codec, lost->extradata, lost->extradata_size);
    avcodec_free_context(&lost);
    if (ret < 0) {
        write_err(err_buf, err_cap, "reopening the video decoder in software failed", ret);
    }
    return ret;
}

int wd_video_decoder_send(
    WdVideoDecoder *dec,
    const uint8_t *data,
    size_t len,
    int64_t pts_us,
    char *err_buf,
    size_t err_cap
) {
    int ret;
    if (!data) {
        ret = avcodec_send_packet(dec->ctx, NULL);
        if (ret == AVERROR_EOF) {
            return 0;
        }
    } else {
        if (len > (size_t)INT_MAX) {
            write_err(err_buf, err_cap, "decoder input exceeds INT_MAX", 0);
            return AVERROR(EINVAL);
        }
        ret = av_new_packet(dec->pkt, (int)len);
        if (ret >= 0) {
            memcpy(dec->pkt->data, data, len);
            dec->pkt->pts = pts_us;
            ret = avcodec_send_packet(dec->ctx, dec->pkt);
            av_packet_unref(dec->pkt);
        }
    }
    if (ret < 0) {
        write_err(err_buf, err_cap, "avcodec_send_packet(video) failed", ret);
        return ret;
    }
    return 0;
}

int wd_video_decoder_receive(
    WdVideoDecoder *dec,
    AVFrame **out_frame,
    WdVideoFrameInfo *out,
    char *err_buf,
    size_t err_cap
) {
    *out_frame = NULL;
    AVFrame *frame = av_frame_alloc();
    if (!frame) {
        write_err(err_buf, err_cap, "av_frame_alloc failed", 0);
        return AVERROR(ENOMEM);
    }
    int ret = avcodec_receive_frame(dec->ctx, frame);
    if (ret == AVERROR(EAGAIN) || ret == AVERROR_EOF) {
        av_frame_free(&frame);
        return 0;
    }
    if (ret < 0) {
        av_frame_free(&frame);
        write_err(err_buf, err_cap, "avcodec_receive_frame(video) failed", ret);
        return ret;
    }

    out->on_chip = 0;
    switch (frame->format) {
        case AV_PIX_FMT_YUV420P:
        case AV_PIX_FMT_YUVJ420P:
            out->bit_depth = 8;
            break;
        case AV_PIX_FMT_YUV420P10LE:
            out->bit_depth = 10;
            break;
#ifdef _WIN32
        case AV_PIX_FMT_D3D11:
            out->on_chip = 1;
            break;
#endif
        default:
            av_frame_free(&frame);
            write_err(err_buf, err_cap, "decoded video is not 4:2:0 with 8 or 10 bits", 0);
            return AVERROR(ENOSYS);
    }
    for (int plane = 0; plane < 3; plane++) {
        out->planes[plane] = frame->data[plane];
        out->linesize[plane] = frame->linesize[plane];
    }
    out->width = frame->width;
    out->height = frame->height;
    out->full_range = frame->color_range == AVCOL_RANGE_JPEG
        || frame->format == AV_PIX_FMT_YUVJ420P;
    out->matrix = frame->colorspace;
    out->key = (frame->flags & AV_FRAME_FLAG_KEY) != 0;
    out->pts_us = frame->best_effort_timestamp;
    *out_frame = frame;
    return 1;
}

void wd_video_frame_free(AVFrame *frame) {
    av_frame_free(&frame);
}

void wd_video_decoder_flush(WdVideoDecoder *dec) {
    avcodec_flush_buffers(dec->ctx);
}
