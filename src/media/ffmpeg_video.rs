use std::ffi::{c_char, c_int, c_void};
use std::ptr::NonNull;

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
    pts_us: i64,
}

extern "C" {
    fn wd_video_decoder_available(hevc: c_int) -> c_int;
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

impl VideoCodec {
    pub(crate) fn is_available(self) -> bool {
        unsafe { wd_video_decoder_available(c_int::from(self == Self::Hevc)) != 0 }
    }
}

pub(crate) struct VideoDecoder {
    raw: NonNull<WdVideoDecoder>,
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
            .map(|raw| Self { raw })
            .ok_or_else(|| MediaError::new(read_err_buf(&err_buf)))
    }

    pub(crate) fn decode(
        &mut self,
        bytes: &[u8],
        pts_us: i64,
    ) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        self.send(bytes.as_ptr(), bytes.len(), pts_us)?;
        self.receive_all()
    }

    pub(crate) fn finish(&mut self) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        self.send(std::ptr::null(), 0, 0)?;
        self.receive_all()
    }

    pub(crate) fn flush(&mut self) {
        unsafe { wd_video_decoder_flush(self.raw.as_ptr()) }
    }

    fn send(&mut self, data: *const u8, len: usize, pts_us: i64) -> Result<(), MediaError> {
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

    fn receive_all(&mut self) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        let mut frames = Vec::new();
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
                pts_us: 0,
            };
            let mut err_buf = [0 as c_char; 256];
            let ret = unsafe {
                wd_video_decoder_receive(
                    self.raw.as_ptr(),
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
                return Ok(frames);
            };
            frames.push(DecodedVideoFrame { raw, info });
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

    pub(crate) fn middle_to_rgba(
        &self,
        (width, height): (u32, u32),
        halved: bool,
    ) -> (u32, u32, Vec<u8>) {
        const AVCOL_SPC_BT709: c_int = 1;
        const AVCOL_SPC_BT470BG: c_int = 5;
        const AVCOL_SPC_SMPTE170M: c_int = 6;
        const AVCOL_SPC_BT2020_NCL: c_int = 9;
        const HIGH_DEFINITION_ROWS: c_int = 720;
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
            frames.extend(decoder.decode(access_unit, index as i64 * 40_000).unwrap());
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

    fn assert_red_then_blue(frames: &[DecodedVideoFrame]) {
        assert_eq!(frames.len(), 4);
        for (index, frame) in frames.iter().enumerate() {
            assert_eq!((frame.width(), frame.height()), (66, 34));
            assert_eq!(frame.pts_us(), index as i64 * 40_000);
            let expected = if index < 2 { [255, 0, 0] } else { [0, 0, 255] };
            for (kept, halved, size) in [
                ((66, 34), false, (66, 34)),
                ((33, 34), false, (33, 34)),
                ((66, 21), true, (33, 10)),
            ] {
                let (width, height, rgba) = frame.middle_to_rgba(kept, halved);
                assert_eq!((width, height), size);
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
    fn h264_stream_decodes_to_its_colours_in_order() {
        if !VideoCodec::Avc.is_available() {
            return;
        }
        assert_red_then_blue(&decode_fixture(
            VideoCodec::Avc,
            include_bytes!("fixtures/red_blue_66x34.h264"),
        ));
    }

    #[test]
    fn ten_bit_hevc_stream_decodes_to_its_colours_in_order() {
        if !VideoCodec::Hevc.is_available() {
            return;
        }
        assert_red_then_blue(&decode_fixture(
            VideoCodec::Hevc,
            include_bytes!("fixtures/red_blue_66x34_10bit.hevc"),
        ));
    }
}
