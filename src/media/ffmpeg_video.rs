use std::collections::VecDeque;
use std::ffi::{c_char, c_int, c_void};
use std::ptr::NonNull;

#[cfg(windows)]
use windows::{
    core::Interface,
    Win32::{
        Foundation::E_POINTER,
        Graphics::{
            Direct3D11::{
                ID3D11Device, ID3D11Texture2D, D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ,
                D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_READ, D3D11_TEXTURE2D_DESC,
                D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
            },
            Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC},
        },
    },
};

use super::ffmpeg::read_err_buf;
use super::yuv::{yuv420_to_rgba, YuvFormat, YuvPlane};
use super::{MediaError, VideoCodec};

#[repr(C)]
struct WdVideoDecoder {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WdVideoFrameInfo {
    planes: [*const u8; 3],
    linesize: [c_int; 3],
    width: c_int,
    height: c_int,
    bit_depth: c_int,
    full_range: c_int,
    matrix: c_int,
    on_chip: c_int,
    key: c_int,
    pts_us: i64,
}

extern "C" {
    fn wd_video_decoder_available(hevc: c_int) -> c_int;
    fn wd_video_decoder_chip_gone(dec: *const WdVideoDecoder) -> c_int;
    fn wd_video_decoder_reopen_in_software(
        dec: *mut WdVideoDecoder,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_video_decoder_create(
        hevc: c_int,
        threads: c_int,
        csd: *const u8,
        csd_len: usize,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut WdVideoDecoder;
    fn wd_video_decoder_send(
        dec: *mut WdVideoDecoder,
        data: *const u8,
        len: usize,
        pts_us: i64,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_video_decoder_receive(
        dec: *mut WdVideoDecoder,
        out_frame: *mut *mut c_void,
        out: *mut WdVideoFrameInfo,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_video_decoder_flush(dec: *mut WdVideoDecoder);
    fn wd_video_decoder_destroy(dec: *mut WdVideoDecoder);
    fn wd_video_frame_free(frame: *mut c_void);
}

#[cfg(test)]
extern "C" {
    fn wd_video_decoder_pretend_chip_gone(dec: *mut WdVideoDecoder);
}

#[cfg(windows)]
extern "C" {
    fn wd_video_frame_chip(frame: *const c_void) -> *mut c_void;
    fn wd_video_frame_draw(
        frame: *const c_void,
        kept_width: c_int,
        kept_height: c_int,
        target: *mut c_void,
    ) -> windows::core::HRESULT;
}

impl VideoCodec {
    pub(crate) fn is_available(self) -> bool {
        unsafe { wd_video_decoder_available(c_int::from(self == Self::Hevc)) != 0 }
    }
}

const MAX_KEPT_BYTES: usize = 64 * 1024 * 1024;

struct Unit {
    bytes: Vec<u8>,
    pts_us: i64,
}

pub(crate) struct VideoDecoder {
    raw: NonNull<WdVideoDecoder>,
    codec_config: Vec<Vec<u8>>,
    kept: VecDeque<Unit>,
    truncated: bool,
    last_handed_out: Option<i64>,
    skip_through: Option<i64>,
}

unsafe impl Send for VideoDecoder {}

impl VideoDecoder {
    pub(crate) fn new(codec: VideoCodec, csd: &[u8]) -> Result<Self, MediaError> {
        const MAX_THREADS: usize = 8;
        let threads = std::thread::available_parallelism()
            .map_or(1, |count| count.get())
            .min(MAX_THREADS);
        let mut err_buf = [0 as c_char; 256];
        let raw = unsafe {
            wd_video_decoder_create(
                c_int::from(codec == VideoCodec::Hevc),
                threads as c_int,
                csd.as_ptr(),
                csd.len(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        NonNull::new(raw)
            .map(|raw| Self {
                raw,
                codec_config: Vec::new(),
                kept: VecDeque::new(),
                truncated: false,
                last_handed_out: None,
                skip_through: None,
            })
            .ok_or_else(|| MediaError::new(read_err_buf(&err_buf)))
    }

    pub(crate) fn decode(
        &mut self,
        bytes: Vec<u8>,
        pts_us: i64,
    ) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        let sent = self.send(bytes.as_ptr(), bytes.len(), pts_us);
        self.keep(Unit { bytes, pts_us });
        let mut frames = Vec::new();
        let received =
            sent.and_then(|()| Self::receive_all(self.raw, &mut frames, &mut self.skip_through));
        self.settle(received, frames, false)
    }

    pub(crate) fn decode_codec_config(&mut self, bytes: Vec<u8>) -> Result<(), MediaError> {
        let sent = self.send(bytes.as_ptr(), bytes.len(), 0);
        if !self.codec_config.contains(&bytes) {
            self.codec_config.push(bytes);
        }
        self.settle(sent, Vec::new(), false).map(drop)
    }

    pub(crate) fn finish(&mut self) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        let mut frames = Vec::new();
        let received = self
            .send(std::ptr::null(), 0, 0)
            .and_then(|()| Self::receive_all(self.raw, &mut frames, &mut self.skip_through));
        self.settle(received, frames, true)
    }

    pub(crate) fn flush(&mut self) {
        self.kept.clear();
        self.truncated = false;
        self.last_handed_out = None;
        self.skip_through = None;
        unsafe { wd_video_decoder_flush(self.raw.as_ptr()) }
    }

    #[cfg(test)]
    fn pretend_chip_gone(&mut self) {
        unsafe { wd_video_decoder_pretend_chip_gone(self.raw.as_ptr()) }
    }

    fn keep(&mut self, unit: Unit) {
        self.kept.push_back(unit);
        while self.kept.len() > 1 && self.kept_bytes() > MAX_KEPT_BYTES {
            self.kept.pop_front();
            self.truncated = true;
        }
    }

    fn kept_bytes(&self) -> usize {
        self.kept.iter().map(|unit| unit.bytes.len()).sum()
    }

    fn forget_before(&mut self, key_frame_pts_us: i64) {
        let Some(key_frame) = self
            .kept
            .iter()
            .position(|unit| unit.pts_us == key_frame_pts_us)
        else {
            return;
        };
        self.kept.drain(..key_frame);
        self.truncated = false;
    }

    fn chip_gone(&self) -> bool {
        unsafe { wd_video_decoder_chip_gone(self.raw.as_ptr()) != 0 }
    }

    fn settle(
        &mut self,
        result: Result<(), MediaError>,
        mut frames: Vec<DecodedVideoFrame>,
        ended: bool,
    ) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        if self.chip_gone() {
            frames = self.replay_in_software(ended)?;
        } else {
            result?;
        }
        for key_frame in frames.iter().filter(|frame| frame.info.key != 0) {
            self.forget_before(key_frame.info.pts_us);
        }
        if let Some(latest) = frames.iter().map(|frame| frame.info.pts_us).max() {
            self.last_handed_out =
                Some(self.last_handed_out.map_or(latest, |last| last.max(latest)));
        }
        Ok(frames)
    }

    fn replay_in_software(&mut self, ended: bool) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        if self.truncated {
            return Err(MediaError::new(
                "the graphics chip stopped and the video since the last key frame is too long to replay",
            ));
        }
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_video_decoder_reopen_in_software(
                self.raw.as_ptr(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        self.skip_through = self.last_handed_out;
        let mut frames = Vec::new();
        for config in &self.codec_config {
            self.send(config.as_ptr(), config.len(), 0)?;
        }
        for unit in &self.kept {
            self.send(unit.bytes.as_ptr(), unit.bytes.len(), unit.pts_us)?;
            Self::receive_all(self.raw, &mut frames, &mut self.skip_through)?;
        }
        if ended {
            self.send(std::ptr::null(), 0, 0)?;
            Self::receive_all(self.raw, &mut frames, &mut self.skip_through)?;
        }
        Ok(frames)
    }

    fn send(&self, data: *const u8, len: usize, pts_us: i64) -> Result<(), MediaError> {
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_video_decoder_send(
                self.raw.as_ptr(),
                data,
                len,
                pts_us,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(())
    }

    fn receive_all(
        decoder: NonNull<WdVideoDecoder>,
        frames: &mut Vec<DecodedVideoFrame>,
        skip_through: &mut Option<i64>,
    ) -> Result<(), MediaError> {
        loop {
            let mut raw = std::ptr::null_mut();
            let mut info = WdVideoFrameInfo {
                planes: [std::ptr::null(); 3],
                linesize: [0; 3],
                width: 0,
                height: 0,
                bit_depth: 0,
                full_range: 0,
                matrix: 0,
                on_chip: 0,
                key: 0,
                pts_us: 0,
            };
            let mut err_buf = [0 as c_char; 256];
            let ret = unsafe {
                wd_video_decoder_receive(
                    decoder.as_ptr(),
                    &mut raw,
                    &mut info,
                    err_buf.as_mut_ptr(),
                    err_buf.len(),
                )
            };
            if ret < 0 {
                return Err(MediaError::new(read_err_buf(&err_buf)));
            }
            let Some(raw) = NonNull::new(raw) else {
                return Ok(());
            };
            let frame = DecodedVideoFrame { raw, info };
            if skip_through.is_some_and(|last| frame.info.pts_us <= last) {
                continue;
            }
            *skip_through = None;
            frames.push(frame);
        }
    }
}

impl Drop for VideoDecoder {
    fn drop(&mut self) {
        unsafe { wd_video_decoder_destroy(self.raw.as_ptr()) }
    }
}

pub(crate) struct DecodedVideoFrame {
    raw: NonNull<c_void>,
    info: WdVideoFrameInfo,
}

unsafe impl Send for DecodedVideoFrame {}

impl DecodedVideoFrame {
    pub(crate) fn width(&self) -> u32 {
        self.info.width as u32
    }

    pub(crate) fn height(&self) -> u32 {
        self.info.height as u32
    }

    pub(crate) fn pts_us(&self) -> i64 {
        self.info.pts_us
    }

    pub(crate) fn to_rgba(
        &self,
        kept: (u32, u32),
        view: (u32, u32),
    ) -> Result<(u32, u32, Vec<u8>), MediaError> {
        #[cfg(windows)]
        if let Some(chip) = self.chip() {
            let size = self.rgba_size(kept, view);
            return Ok((size.0, size.1, self.read_from_chip(&chip, kept, size)?));
        }
        Ok(self.middle_to_rgba(kept, view))
    }

    fn middle_to_rgba(
        &self,
        (width, height): (u32, u32),
        (view_width, view_height): (u32, u32),
    ) -> (u32, u32, Vec<u8>) {
        const AVCOL_SPC_BT709: c_int = 1;
        const AVCOL_SPC_BT470BG: c_int = 5;
        const AVCOL_SPC_SMPTE170M: c_int = 6;
        const AVCOL_SPC_BT2020_NCL: c_int = 9;
        const HIGH_DEFINITION_ROWS: c_int = 720;
        let halved = is_halved((width, height), (view_width, view_height));
        let (kr, kb) = match self.info.matrix {
            AVCOL_SPC_BT2020_NCL => (0.2627, 0.0593),
            AVCOL_SPC_BT470BG | AVCOL_SPC_SMPTE170M => (0.299, 0.114),
            AVCOL_SPC_BT709 => (0.2126, 0.0722),
            _ if self.info.height >= HIGH_DEFINITION_ROWS => (0.2126, 0.0722),
            _ => (0.299, 0.114),
        };
        let format = YuvFormat {
            width: width as usize,
            height: height as usize,
            bit_depth: self.info.bit_depth as u32,
            full_range: self.info.full_range != 0,
            kr,
            kb,
        };
        let chroma_left = (self.width() - width) as usize / 4;
        let chroma_top = (self.height() - height) as usize / 4;
        let rgba = if self.info.bit_depth == 8 {
            let planes = [0, 1, 2].map(|plane| self.plane::<u8>(plane, chroma_left, chroma_top));
            yuv420_to_rgba(planes, format, halved)
        } else {
            let planes = [0, 1, 2].map(|plane| self.plane::<u16>(plane, chroma_left, chroma_top));
            yuv420_to_rgba(planes, format, halved)
        };
        let scale = if halved { 2 } else { 1 };
        (width / scale, height / scale, rgba)
    }

    fn plane<T>(&self, plane: usize, chroma_left: usize, chroma_top: usize) -> YuvPlane<'_, T> {
        let stride = self.info.linesize[plane] as usize / size_of::<T>();
        let (width, height) = (self.info.width as usize, self.info.height as usize);
        let (width, height) = if plane == 0 {
            (width, height)
        } else {
            (width.div_ceil(2), height.div_ceil(2))
        };
        let len = stride * (height - 1) + width;
        let samples =
            unsafe { std::slice::from_raw_parts(self.info.planes[plane].cast::<T>(), len) };
        let scale = if plane == 0 { 2 } else { 1 };
        YuvPlane {
            samples: &samples[(chroma_top * stride + chroma_left) * scale..],
            stride,
        }
    }
}

fn is_halved(kept: (u32, u32), view: (u32, u32)) -> bool {
    kept.0 >= 2 * view.0 && kept.1 >= 2 * view.1
}

#[cfg(windows)]
impl DecodedVideoFrame {
    pub(crate) fn chip(&self) -> Option<ID3D11Device> {
        if self.info.on_chip == 0 {
            return None;
        }
        unsafe {
            let raw = wd_video_frame_chip(self.raw.as_ptr());
            ID3D11Device::from_raw_borrowed(&raw).cloned()
        }
    }

    pub(crate) fn rgba_size(&self, kept: (u32, u32), view: (u32, u32)) -> (u32, u32) {
        if self.info.on_chip != 0 {
            (view.0.min(kept.0), view.1.min(kept.1))
        } else if is_halved(kept, view) {
            (kept.0 / 2, kept.1 / 2)
        } else {
            kept
        }
    }

    pub(crate) fn draw(
        &self,
        kept: (u32, u32),
        target: &ID3D11Texture2D,
    ) -> windows::core::Result<()> {
        unsafe {
            wd_video_frame_draw(
                self.raw.as_ptr(),
                kept.0 as c_int,
                kept.1 as c_int,
                target.as_raw(),
            )
        }
        .ok()
    }

    fn read_from_chip(
        &self,
        chip: &ID3D11Device,
        kept: (u32, u32),
        (width, height): (u32, u32),
    ) -> windows::core::Result<Vec<u8>> {
        let mut description = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
            ..Default::default()
        };
        let texture = |description: &D3D11_TEXTURE2D_DESC| {
            let mut texture = None;
            unsafe { chip.CreateTexture2D(description, None, Some(&mut texture)) }?;
            texture.ok_or_else(|| windows::core::Error::from(E_POINTER))
        };
        let drawn = texture(&description)?;
        description.Usage = D3D11_USAGE_STAGING;
        description.BindFlags = 0;
        description.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let readable = texture(&description)?;
        self.draw(kept, &drawn)?;
        let row_bytes = width as usize * 4;
        let mut rgba = Vec::with_capacity(row_bytes * height as usize);
        unsafe {
            let context = chip.GetImmediateContext()?;
            context.CopyResource(&readable, &drawn);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&readable, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for row in 0..height as usize {
                let start = mapped
                    .pData
                    .cast::<u8>()
                    .add(row * mapped.RowPitch as usize);
                rgba.extend_from_slice(std::slice::from_raw_parts(start, row_bytes));
            }
            context.Unmap(&readable, 0);
        }
        Ok(rgba)
    }
}

impl Drop for DecodedVideoFrame {
    fn drop(&mut self) {
        unsafe { wd_video_frame_free(self.raw.as_ptr()) }
    }
}

#[cfg(test)]
pub(crate) fn h264_test_access_units() -> Vec<&'static [u8]> {
    tests::access_units(include_bytes!("fixtures/red_blue_66x34.h264"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_fixture(codec: VideoCodec, stream: &[u8]) -> Vec<DecodedVideoFrame> {
        let mut decoder = VideoDecoder::new(codec, &[]).unwrap();
        let mut frames = Vec::new();
        for (index, access_unit) in access_units(stream).into_iter().enumerate() {
            frames.extend(
                decoder
                    .decode(access_unit.to_vec(), index as i64 * 40_000)
                    .unwrap(),
            );
        }
        frames.extend(decoder.finish().unwrap());
        frames
    }

    fn decode_fixture_losing_the_chip_after(
        unit_count: usize,
        stream: &[u8],
    ) -> Vec<DecodedVideoFrame> {
        let mut decoder = VideoDecoder::new(VideoCodec::Avc, &[]).unwrap();
        let mut frames = Vec::new();
        for (index, access_unit) in access_units(stream).into_iter().enumerate() {
            if index == unit_count {
                decoder.pretend_chip_gone();
            }
            frames.extend(
                decoder
                    .decode(access_unit.to_vec(), index as i64 * 40_000)
                    .unwrap(),
            );
        }
        frames.extend(decoder.finish().unwrap());
        frames
    }

    pub(super) fn access_units(stream: &[u8]) -> Vec<&[u8]> {
        const DELIMITER: &[u8] = b"\0\0\0\x01";
        let starts: Vec<usize> = stream
            .windows(6)
            .enumerate()
            .filter(|(_, bytes)| {
                bytes.starts_with(DELIMITER) && matches!(bytes[4..], [0x09, _] | [0x46, 0x01])
            })
            .map(|(index, _)| index)
            .collect();
        starts
            .iter()
            .zip(starts.iter().skip(1).chain([&stream.len()]))
            .map(|(start, end)| &stream[*start..*end])
            .collect()
    }

    fn assert_red_then_blue(codec: VideoCodec, stream: &[u8]) {
        for (kept, view) in [
            ((66, 34), (66, 34)),
            ((33, 34), (33, 34)),
            ((66, 21), (33, 10)),
        ] {
            let frames = decode_fixture(codec, stream);
            assert_eq!(frames.len(), 4);
            for (index, frame) in frames.into_iter().enumerate() {
                assert_eq!((frame.width(), frame.height()), (66, 34));
                assert_eq!(frame.pts_us(), index as i64 * 40_000);
                let expected = if index < 2 { [255, 0, 0] } else { [0, 0, 255] };
                let (width, height, rgba) = frame.to_rgba(kept, view).unwrap();
                assert_eq!((width, height), view);
                assert_eq!(rgba.len(), (width * height * 4) as usize);
                for pixel in rgba.chunks_exact(4) {
                    for (actual, expected) in pixel.iter().zip(expected) {
                        assert!(actual.abs_diff(expected) <= 6, "frame {index}: {pixel:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn chip_picture_is_the_window_pixels_but_never_more_than_the_video_has() {
        if !VideoCodec::Avc.is_available() {
            return;
        }
        for (view, on_chip_size, in_memory_size) in [
            ((58, 30), (58, 30), (66, 34)),
            ((132, 68), (66, 34), (66, 34)),
            ((33, 17), (33, 17), (33, 17)),
        ] {
            let frames = decode_fixture(
                VideoCodec::Avc,
                include_bytes!("fixtures/red_blue_66x34.h264"),
            );
            for frame in frames {
                let expected = if frame.info.on_chip != 0 {
                    on_chip_size
                } else {
                    in_memory_size
                };
                let (width, height, rgba) = frame.to_rgba((66, 34), view).unwrap();
                assert_eq!((width, height), expected);
                assert_eq!(rgba.len(), (width * height * 4) as usize);
            }
        }
    }

    #[test]
    fn stream_carries_on_in_software_in_order_when_the_chip_is_lost_part_way() {
        if !VideoCodec::Avc.is_available() {
            return;
        }
        let frames =
            decode_fixture_losing_the_chip_after(2, include_bytes!("fixtures/red_blue_66x34.h264"));
        assert_eq!(frames.len(), 4);
        for (index, frame) in frames.into_iter().enumerate() {
            assert_eq!(frame.pts_us(), index as i64 * 40_000);
            if index >= 2 {
                assert_eq!(frame.info.on_chip, 0);
            }
            let expected = if index < 2 { [255, 0, 0] } else { [0, 0, 255] };
            let (_, _, rgba) = frame.to_rgba((66, 34), (66, 34)).unwrap();
            for (actual, expected) in rgba[..3].iter().zip(expected) {
                assert!(actual.abs_diff(expected) <= 6, "frame {index}: {rgba:?}");
            }
        }
    }

    #[test]
    fn h264_stream_decodes_to_its_colours_in_order() {
        if !VideoCodec::Avc.is_available() {
            return;
        }
        assert_red_then_blue(
            VideoCodec::Avc,
            include_bytes!("fixtures/red_blue_66x34.h264"),
        );
    }

    #[test]
    fn ten_bit_hevc_stream_decodes_to_its_colours_in_order() {
        if !VideoCodec::Hevc.is_available() {
            return;
        }
        assert_red_then_blue(
            VideoCodec::Hevc,
            include_bytes!("fixtures/red_blue_66x34_10bit.hevc"),
        );
    }
}
