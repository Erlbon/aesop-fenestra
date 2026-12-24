use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io::{Read, Seek, SeekFrom, Write};
use std::ptr::NonNull;

use super::{
    AudioDecoderConfig, AudioEncoderConfig, DecodedPcmFrame, EncodedPacket, ExtractedSample,
    ExtractorTrackInfo, MediaError, MuxerTrackConfig,
};

#[repr(C)]
struct WdAudioEncoder {
    _private: [u8; 0],
}

#[repr(C)]
struct WdMuxer {
    _private: [u8; 0],
}

#[repr(C)]
struct WdExtractor {
    _private: [u8; 0],
}

#[repr(C)]
struct WdAudioDecoder {
    _private: [u8; 0],
}

#[repr(C)]
struct WdTrackInfo {
    codec_kind: c_int,
    is_audio: c_int,
    sample_rate: c_int,
    channels: c_int,
    bit_rate: c_int,
    duration_us: i64,
    max_input_size: c_int,
    extradata: *const u8,
    extradata_len: usize,
}

#[repr(C)]
struct WdExtractedPacket {
    track_index: c_int,
    data: *const u8,
    len: usize,
    pts_us: i64,
    duration_us: i64,
    is_sync: c_int,
}

type WdIoReadFn = extern "C" fn(opaque: *mut c_void, buf: *mut u8, buf_size: c_int) -> c_int;
type WdPcmCallback = extern "C" fn(
    userdata: *mut c_void,
    pcm_bytes: *const u8,
    byte_len: usize,
    pts_us: i64,
    sample_rate: c_int,
    channels: c_int,
);

const AVERROR_EOF: c_int =
    -(('E' as c_int) | (('O' as c_int) << 8) | (('F' as c_int) << 16) | ((' ' as c_int) << 24));

const WD_CODEC_AAC: c_int = 1;
const WD_CODEC_MP3: c_int = 2;
const WD_CODEC_VORBIS: c_int = 3;
const WD_CODEC_OPUS: c_int = 4;
const WD_CODEC_FLAC: c_int = 5;
const WD_CODEC_PCM_S16LE: c_int = 6;
const WD_CODEC_PCM_F32LE: c_int = 7;

type WdPacketCallback = extern "C" fn(
    userdata: *mut c_void,
    data: *const u8,
    len: usize,
    pts_us: i64,
    dts_us: i64,
    duration_us: i64,
    is_keyframe: c_int,
);

type WdIoWriteFn = extern "C" fn(opaque: *mut c_void, buf: *const u8, buf_size: c_int) -> c_int;
type WdIoSeekFn = extern "C" fn(opaque: *mut c_void, offset: i64, whence: c_int) -> i64;

const AVSEEK_SIZE: c_int = 0x10000;
const SEEK_SET: c_int = 0;
const SEEK_CUR: c_int = 1;
const SEEK_END: c_int = 2;

extern "C" {
    fn wd_aac_encoder_create(
        sample_rate: c_int,
        channels: c_int,
        bit_rate: c_int,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut WdAudioEncoder;
    fn wd_aac_encoder_extradata(enc: *const WdAudioEncoder, out_len: *mut usize) -> *const u8;
    fn wd_aac_encoder_frame_size(enc: *const WdAudioEncoder) -> c_int;
    fn wd_aac_encoder_push_s16(
        enc: *mut WdAudioEncoder,
        pcm_bytes: *const u8,
        byte_len: usize,
        pts_us: i64,
        cb: WdPacketCallback,
        userdata: *mut c_void,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_aac_encoder_flush(
        enc: *mut WdAudioEncoder,
        cb: WdPacketCallback,
        userdata: *mut c_void,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_aac_encoder_destroy(enc: *mut WdAudioEncoder);

    fn wd_muxer_create(
        format_name: *const c_char,
        write_fn: WdIoWriteFn,
        seek_fn: Option<WdIoSeekFn>,
        io_opaque: *mut c_void,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut WdMuxer;
    fn wd_muxer_add_aac_track(
        mux: *mut WdMuxer,
        sample_rate: c_int,
        channels: c_int,
        bit_rate: c_int,
        csd0: *const u8,
        csd0_len: usize,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_muxer_start(mux: *mut WdMuxer, err_buf: *mut c_char, err_cap: usize) -> c_int;
    fn wd_muxer_write_sample(
        mux: *mut WdMuxer,
        track_index: c_int,
        data: *const u8,
        len: usize,
        pts_us: i64,
        is_keyframe: c_int,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_muxer_stop(mux: *mut WdMuxer, err_buf: *mut c_char, err_cap: usize) -> c_int;
    fn wd_muxer_destroy(mux: *mut WdMuxer);

    fn wd_extractor_open(
        read_fn: WdIoReadFn,
        seek_fn: Option<WdIoSeekFn>,
        io_opaque: *mut c_void,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut WdExtractor;
    fn wd_extractor_track_count(ext: *const WdExtractor) -> c_int;
    fn wd_extractor_track_info(
        ext: *const WdExtractor,
        track_index: c_int,
        out: *mut WdTrackInfo,
    ) -> c_int;
    fn wd_extractor_read_packet(
        ext: *mut WdExtractor,
        out: *mut WdExtractedPacket,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_extractor_seek(
        ext: *mut WdExtractor,
        stream_index: c_int,
        time_us: i64,
        mode: c_int,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_extractor_destroy(ext: *mut WdExtractor);

    fn wd_audio_decoder_create(
        codec_kind: c_int,
        sample_rate: c_int,
        channels: c_int,
        csd0: *const u8,
        csd0_len: usize,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> *mut WdAudioDecoder;
    fn wd_audio_decoder_decode(
        dec: *mut WdAudioDecoder,
        data: *const u8,
        len: usize,
        pts_us: i64,
        cb: WdPcmCallback,
        userdata: *mut c_void,
        err_buf: *mut c_char,
        err_cap: usize,
    ) -> c_int;
    fn wd_audio_decoder_flush_buffers(dec: *mut WdAudioDecoder);
    fn wd_audio_decoder_destroy(dec: *mut WdAudioDecoder);
}

pub(super) fn read_err_buf(buf: &[c_char]) -> String {
    unsafe { CStr::from_ptr(buf.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

extern "C" fn collect_packet(
    userdata: *mut c_void,
    data: *const u8,
    len: usize,
    pts_us: i64,
    dts_us: i64,
    duration_us: i64,
    is_keyframe: c_int,
) {
    if userdata.is_null() || data.is_null() || len == 0 {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let out = unsafe { &mut *(userdata as *mut Vec<EncodedPacket>) };
        let slice = unsafe { std::slice::from_raw_parts(data, len) };
        out.push(EncodedPacket {
            bytes: slice.to_vec(),
            pts_us,
            dts_us,
            duration_us,
            is_keyframe: is_keyframe != 0,
        });
    }));
}

pub(crate) struct AudioEncoder {
    raw: NonNull<WdAudioEncoder>,
    csd0: Vec<u8>,
    frame_size: usize,
}

impl AudioEncoder {
    pub(crate) fn new_aac(config: AudioEncoderConfig) -> Result<Self, MediaError> {
        let mut err_buf = [0 as c_char; 256];
        let ptr = unsafe {
            wd_aac_encoder_create(
                config.sample_rate as c_int,
                c_int::from(config.channels),
                config.bit_rate as c_int,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        let Some(raw) = NonNull::new(ptr) else {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        };
        let mut extra_len = 0usize;
        let extra_ptr = unsafe { wd_aac_encoder_extradata(raw.as_ptr(), &mut extra_len) };
        let csd0 = if !extra_ptr.is_null() && extra_len > 0 {
            unsafe { std::slice::from_raw_parts(extra_ptr, extra_len) }.to_vec()
        } else {
            Vec::new()
        };
        let frame_size = unsafe { wd_aac_encoder_frame_size(raw.as_ptr()) }.max(1) as usize;
        Ok(Self {
            raw,
            csd0,
            frame_size,
        })
    }

    pub(crate) fn codec_specific_data(&self) -> &[u8] {
        &self.csd0
    }

    #[allow(dead_code)]
    pub(crate) fn frame_size(&self) -> usize {
        self.frame_size
    }

    pub(crate) fn push_pcm_s16(
        &mut self,
        pcm_bytes: &[u8],
        pts_us: i64,
    ) -> Result<Vec<EncodedPacket>, MediaError> {
        let mut packets = Vec::new();
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_aac_encoder_push_s16(
                self.raw.as_ptr(),
                pcm_bytes.as_ptr(),
                pcm_bytes.len(),
                pts_us,
                collect_packet,
                (&mut packets as *mut Vec<EncodedPacket>).cast::<c_void>(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(packets)
    }

    pub(crate) fn flush(&mut self) -> Result<Vec<EncodedPacket>, MediaError> {
        let mut packets = Vec::new();
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_aac_encoder_flush(
                self.raw.as_ptr(),
                collect_packet,
                (&mut packets as *mut Vec<EncodedPacket>).cast::<c_void>(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(packets)
    }
}

impl Drop for AudioEncoder {
    fn drop(&mut self) {
        unsafe {
            wd_aac_encoder_destroy(self.raw.as_ptr());
        }
    }
}

pub(crate) trait MuxerSink: Write + Seek {}
impl<T: Write + Seek> MuxerSink for T {}

struct SinkBox {
    inner: Box<dyn MuxerSink>,
}

extern "C" fn muxer_io_write(opaque: *mut c_void, buf: *const u8, buf_size: c_int) -> c_int {
    if opaque.is_null() || buf_size < 0 {
        return -1;
    }
    if buf_size == 0 {
        return 0;
    }
    if buf.is_null() {
        return -1;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let sink = unsafe { &mut *(opaque as *mut SinkBox) };
        let slice = unsafe { std::slice::from_raw_parts(buf, buf_size as usize) };
        match sink.inner.write_all(slice) {
            Ok(()) => buf_size,
            Err(_) => -1,
        }
    }))
    .unwrap_or(-1)
}

extern "C" fn muxer_io_seek(opaque: *mut c_void, offset: i64, whence: c_int) -> i64 {
    if opaque.is_null() {
        return -1;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let sink = unsafe { &mut *(opaque as *mut SinkBox) };
        if (whence & AVSEEK_SIZE) != 0 {
            let Ok(cur) = sink.inner.stream_position() else {
                return -1;
            };
            let Ok(end) = sink.inner.seek(SeekFrom::End(0)) else {
                return -1;
            };
            if sink.inner.seek(SeekFrom::Start(cur)).is_err() {
                return -1;
            }
            return end as i64;
        }
        let base = whence & !AVSEEK_SIZE;
        let seek_from = match base {
            SEEK_SET => {
                let Ok(pos) = u64::try_from(offset) else {
                    return -1;
                };
                SeekFrom::Start(pos)
            }
            SEEK_CUR => SeekFrom::Current(offset),
            SEEK_END => SeekFrom::End(offset),
            _ => return -1,
        };
        match sink.inner.seek(seek_from) {
            Ok(pos) => pos as i64,
            Err(_) => -1,
        }
    }))
    .unwrap_or(-1)
}

pub(crate) struct MediaMuxerWriter {
    raw: NonNull<WdMuxer>,
    sink: *mut SinkBox,
}

impl MediaMuxerWriter {
    pub(crate) fn create_mp4<W: Write + Seek + 'static>(sink: W) -> Result<Self, MediaError> {
        let fmt_name = CString::new("mp4").expect("static format name");
        let sink_ptr = Box::into_raw(Box::new(SinkBox {
            inner: Box::new(sink),
        }));
        let mut err_buf = [0 as c_char; 256];
        let ptr = unsafe {
            wd_muxer_create(
                fmt_name.as_ptr(),
                muxer_io_write,
                Some(muxer_io_seek),
                sink_ptr.cast::<c_void>(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        let Some(raw) = NonNull::new(ptr) else {
            unsafe {
                drop(Box::from_raw(sink_ptr));
            }
            return Err(MediaError::new(read_err_buf(&err_buf)));
        };
        Ok(Self {
            raw,
            sink: sink_ptr,
        })
    }

    pub(crate) fn add_audio_track(&mut self, config: &MuxerTrackConfig) -> Result<i32, MediaError> {
        let mut err_buf = [0 as c_char; 256];
        let csd_ptr = if config.csd0.is_empty() {
            std::ptr::null()
        } else {
            config.csd0.as_ptr()
        };
        let idx = unsafe {
            wd_muxer_add_aac_track(
                self.raw.as_ptr(),
                config.sample_rate as c_int,
                c_int::from(config.channels),
                config.bit_rate as c_int,
                csd_ptr,
                config.csd0.len(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if idx < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(idx)
    }

    pub(crate) fn start(&mut self) -> Result<(), MediaError> {
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe { wd_muxer_start(self.raw.as_ptr(), err_buf.as_mut_ptr(), err_buf.len()) };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(())
    }

    pub(crate) fn write_sample(
        &mut self,
        track_index: i32,
        bytes: &[u8],
        pts_us: i64,
        is_keyframe: bool,
    ) -> Result<(), MediaError> {
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_muxer_write_sample(
                self.raw.as_ptr(),
                track_index as c_int,
                bytes.as_ptr(),
                bytes.len(),
                pts_us,
                c_int::from(is_keyframe),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(())
    }

    pub(crate) fn stop(&mut self) -> Result<(), MediaError> {
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe { wd_muxer_stop(self.raw.as_ptr(), err_buf.as_mut_ptr(), err_buf.len()) };
        if !self.sink.is_null() {
            let sink = unsafe { &mut *self.sink };
            let _ = sink.inner.flush();
        }
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(())
    }
}

impl Drop for MediaMuxerWriter {
    fn drop(&mut self) {
        unsafe {
            wd_muxer_destroy(self.raw.as_ptr());
            if !self.sink.is_null() {
                let mut sink = Box::from_raw(self.sink);
                let _ = sink.inner.flush();
                self.sink = std::ptr::null_mut();
            }
        }
    }
}

fn codec_kind_to_mime(kind: c_int) -> Option<&'static str> {
    match kind {
        WD_CODEC_AAC => Some("audio/mp4a-latm"),
        WD_CODEC_MP3 => Some("audio/mpeg"),
        WD_CODEC_VORBIS => Some("audio/vorbis"),
        WD_CODEC_OPUS => Some("audio/opus"),
        WD_CODEC_FLAC => Some("audio/flac"),
        WD_CODEC_PCM_S16LE | WD_CODEC_PCM_F32LE => Some("audio/raw"),
        _ => None,
    }
}

fn mime_to_codec_kind(mime: &str) -> Option<c_int> {
    match mime.to_ascii_lowercase().as_str() {
        "audio/mp4a-latm" => Some(WD_CODEC_AAC),
        "audio/mpeg" => Some(WD_CODEC_MP3),
        "audio/vorbis" => Some(WD_CODEC_VORBIS),
        "audio/opus" => Some(WD_CODEC_OPUS),
        "audio/flac" => Some(WD_CODEC_FLAC),
        "audio/raw" => Some(WD_CODEC_PCM_S16LE),
        _ => None,
    }
}

pub(crate) trait ExtractorSource: Read + Seek {}
impl<T: Read + Seek> ExtractorSource for T {}

struct SourceBox {
    inner: Box<dyn ExtractorSource>,
}

extern "C" fn extractor_io_read(opaque: *mut c_void, buf: *mut u8, buf_size: c_int) -> c_int {
    if opaque.is_null() || buf.is_null() || buf_size < 0 {
        return -1;
    }
    if buf_size == 0 {
        return 0;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let source = unsafe { &mut *(opaque as *mut SourceBox) };
        let slice = unsafe { std::slice::from_raw_parts_mut(buf, buf_size as usize) };
        match source.inner.read(slice) {
            Ok(0) => AVERROR_EOF,
            Ok(n) => n as c_int,
            Err(_) => -1,
        }
    }))
    .unwrap_or(-1)
}

extern "C" fn extractor_io_seek(opaque: *mut c_void, offset: i64, whence: c_int) -> i64 {
    if opaque.is_null() {
        return -1;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let source = unsafe { &mut *(opaque as *mut SourceBox) };
        if (whence & AVSEEK_SIZE) != 0 {
            let Ok(cur) = source.inner.stream_position() else {
                return -1;
            };
            let Ok(end) = source.inner.seek(SeekFrom::End(0)) else {
                return -1;
            };
            if source.inner.seek(SeekFrom::Start(cur)).is_err() {
                return -1;
            }
            return end as i64;
        }
        let base = whence & !AVSEEK_SIZE;
        let seek_from = match base {
            SEEK_SET => {
                let Ok(pos) = u64::try_from(offset) else {
                    return -1;
                };
                SeekFrom::Start(pos)
            }
            SEEK_CUR => SeekFrom::Current(offset),
            SEEK_END => SeekFrom::End(offset),
            _ => return -1,
        };
        match source.inner.seek(seek_from) {
            Ok(pos) => pos as i64,
            Err(_) => -1,
        }
    }))
    .unwrap_or(-1)
}

pub(crate) struct MediaExtractorReader {
    raw: NonNull<WdExtractor>,
    source: *mut SourceBox,
    tracks: Vec<ExtractorTrackInfo>,
    selected_tracks: Vec<bool>,
    current: Option<ExtractedSample>,
    reached_eof: bool,
}

impl MediaExtractorReader {
    pub(crate) fn open<R: Read + Seek + 'static>(source: R) -> Result<Self, MediaError> {
        let source_ptr = Box::into_raw(Box::new(SourceBox {
            inner: Box::new(source),
        }));
        let mut err_buf = [0 as c_char; 256];
        let ptr = unsafe {
            wd_extractor_open(
                extractor_io_read,
                Some(extractor_io_seek),
                source_ptr.cast::<c_void>(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        let Some(raw) = NonNull::new(ptr) else {
            unsafe {
                drop(Box::from_raw(source_ptr));
            }
            return Err(MediaError::new(read_err_buf(&err_buf)));
        };

        let track_count = unsafe { wd_extractor_track_count(raw.as_ptr()) }.max(0) as usize;
        let mut tracks = Vec::with_capacity(track_count);
        for index in 0..track_count {
            let mut info = WdTrackInfo {
                codec_kind: 0,
                is_audio: 0,
                sample_rate: 0,
                channels: 0,
                bit_rate: 0,
                duration_us: 0,
                max_input_size: 0,
                extradata: std::ptr::null(),
                extradata_len: 0,
            };
            let ret = unsafe { wd_extractor_track_info(raw.as_ptr(), index as c_int, &mut info) };
            if ret != 0 {
                continue;
            }
            let mime = codec_kind_to_mime(info.codec_kind)
                .unwrap_or(if info.is_audio != 0 {
                    "audio/unknown"
                } else {
                    "application/octet-stream"
                })
                .to_owned();
            let csd0 = if !info.extradata.is_null() && info.extradata_len > 0 {
                unsafe { std::slice::from_raw_parts(info.extradata, info.extradata_len) }.to_vec()
            } else {
                Vec::new()
            };
            tracks.push(ExtractorTrackInfo {
                track_index: index as i32,
                mime,
                is_audio: info.is_audio != 0,
                sample_rate: info.sample_rate,
                channels: info.channels,
                bit_rate: info.bit_rate,
                duration_us: info.duration_us,
                max_input_size: info.max_input_size,
                csd0,
            });
        }

        let selected_tracks = vec![false; tracks.len()];
        Ok(Self {
            raw,
            source: source_ptr,
            tracks,
            selected_tracks,
            current: None,
            reached_eof: false,
        })
    }

    pub(crate) fn tracks(&self) -> &[ExtractorTrackInfo] {
        &self.tracks
    }

    pub(crate) fn select_track(&mut self, index: i32) -> Result<(), MediaError> {
        let Ok(idx) = usize::try_from(index) else {
            return Err(MediaError::new(format!("invalid track index: {index}")));
        };
        if idx >= self.selected_tracks.len() {
            return Err(MediaError::new(format!(
                "track index out of range: {index}"
            )));
        }
        let was_any_selected = self.selected_tracks.iter().any(|&s| s);
        self.selected_tracks[idx] = true;
        if !was_any_selected && self.current.is_none() && !self.reached_eof {
            let _ = self.advance()?;
        }
        Ok(())
    }

    pub(crate) fn unselect_track(&mut self, index: i32) -> Result<(), MediaError> {
        let Ok(idx) = usize::try_from(index) else {
            return Err(MediaError::new(format!("invalid track index: {index}")));
        };
        if idx >= self.selected_tracks.len() {
            return Err(MediaError::new(format!(
                "track index out of range: {index}"
            )));
        }
        self.selected_tracks[idx] = false;
        if self
            .current
            .as_ref()
            .is_some_and(|sample| sample.track_index == index)
        {
            self.current = None;
            if self.selected_tracks.iter().any(|&s| s) && !self.reached_eof {
                let _ = self.advance()?;
            }
        }
        Ok(())
    }

    pub(crate) fn current_sample(&self) -> Option<&ExtractedSample> {
        self.current.as_ref()
    }

    pub(crate) fn advance(&mut self) -> Result<bool, MediaError> {
        self.current = None;
        if !self.selected_tracks.iter().any(|&s| s) {
            return Ok(false);
        }
        let mut err_buf = [0 as c_char; 256];
        loop {
            let mut pkt = WdExtractedPacket {
                track_index: -1,
                data: std::ptr::null(),
                len: 0,
                pts_us: 0,
                duration_us: 0,
                is_sync: 0,
            };
            let ret = unsafe {
                wd_extractor_read_packet(
                    self.raw.as_ptr(),
                    &mut pkt,
                    err_buf.as_mut_ptr(),
                    err_buf.len(),
                )
            };
            if ret == 0 {
                self.reached_eof = true;
                return Ok(false);
            }
            if ret < 0 {
                return Err(MediaError::new(read_err_buf(&err_buf)));
            }
            let Ok(idx) = usize::try_from(pkt.track_index) else {
                continue;
            };
            if !self.selected_tracks.get(idx).copied().unwrap_or(false) {
                continue;
            }
            let bytes = if !pkt.data.is_null() && pkt.len > 0 {
                unsafe { std::slice::from_raw_parts(pkt.data, pkt.len) }.to_vec()
            } else {
                Vec::new()
            };
            self.current = Some(ExtractedSample {
                track_index: pkt.track_index,
                bytes,
                pts_us: pkt.pts_us,
                duration_us: pkt.duration_us,
                is_sync: pkt.is_sync != 0,
            });
            return Ok(true);
        }
    }

    pub(crate) fn seek_to(&mut self, time_us: i64, mode: i32) -> Result<(), MediaError> {
        let primary_track = self
            .selected_tracks
            .iter()
            .position(|&s| s)
            .map(|idx| idx as c_int)
            .unwrap_or(-1);
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_extractor_seek(
                self.raw.as_ptr(),
                primary_track,
                time_us.max(0),
                mode as c_int,
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        self.reached_eof = false;
        self.current = None;
        if self.selected_tracks.iter().any(|&s| s) {
            let _ = self.advance()?;
        }
        Ok(())
    }
}

impl Drop for MediaExtractorReader {
    fn drop(&mut self) {
        unsafe {
            wd_extractor_destroy(self.raw.as_ptr());
            if !self.source.is_null() {
                drop(Box::from_raw(self.source));
                self.source = std::ptr::null_mut();
            }
        }
    }
}

extern "C" fn collect_pcm(
    userdata: *mut c_void,
    pcm_bytes: *const u8,
    byte_len: usize,
    pts_us: i64,
    sample_rate: c_int,
    channels: c_int,
) {
    if userdata.is_null() || pcm_bytes.is_null() || byte_len == 0 {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let out = unsafe { &mut *(userdata as *mut Vec<DecodedPcmFrame>) };
        let slice = unsafe { std::slice::from_raw_parts(pcm_bytes, byte_len) };
        out.push(DecodedPcmFrame {
            bytes: slice.to_vec(),
            pts_us,
            sample_rate: sample_rate.max(0) as u32,
            channels: channels.max(0) as u16,
        });
    }));
}

pub(crate) struct AudioDecoder {
    raw: NonNull<WdAudioDecoder>,
}

impl AudioDecoder {
    pub(crate) fn new(config: &AudioDecoderConfig) -> Result<Self, MediaError> {
        let Some(codec_kind) = mime_to_codec_kind(&config.mime) else {
            return Err(MediaError::new(format!(
                "unsupported audio decoder MIME type: {}",
                config.mime
            )));
        };
        let mut err_buf = [0 as c_char; 256];
        let csd_ptr = if config.csd0.is_empty() {
            std::ptr::null()
        } else {
            config.csd0.as_ptr()
        };
        let ptr = unsafe {
            wd_audio_decoder_create(
                codec_kind,
                config.sample_rate as c_int,
                c_int::from(config.channels),
                csd_ptr,
                config.csd0.len(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        let Some(raw) = NonNull::new(ptr) else {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        };
        Ok(Self { raw })
    }

    pub(crate) fn decode_packet(
        &mut self,
        bytes: &[u8],
        pts_us: i64,
    ) -> Result<Vec<DecodedPcmFrame>, MediaError> {
        let mut frames = Vec::new();
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_audio_decoder_decode(
                self.raw.as_ptr(),
                bytes.as_ptr(),
                bytes.len(),
                pts_us,
                collect_pcm,
                (&mut frames as *mut Vec<DecodedPcmFrame>).cast::<c_void>(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(frames)
    }

    pub(crate) fn flush_eos(&mut self) -> Result<Vec<DecodedPcmFrame>, MediaError> {
        let mut frames = Vec::new();
        let mut err_buf = [0 as c_char; 256];
        let ret = unsafe {
            wd_audio_decoder_decode(
                self.raw.as_ptr(),
                std::ptr::null(),
                0,
                0,
                collect_pcm,
                (&mut frames as *mut Vec<DecodedPcmFrame>).cast::<c_void>(),
                err_buf.as_mut_ptr(),
                err_buf.len(),
            )
        };
        if ret < 0 {
            return Err(MediaError::new(read_err_buf(&err_buf)));
        }
        Ok(frames)
    }

    pub(crate) fn reset_buffers(&mut self) {
        unsafe {
            wd_audio_decoder_flush_buffers(self.raw.as_ptr());
        }
    }
}

impl Drop for AudioDecoder {
    fn drop(&mut self) {
        unsafe {
            wd_audio_decoder_destroy(self.raw.as_ptr());
        }
    }
}
