use std::io::{Read, Seek, Write};

use super::{
    AudioDecoderConfig, AudioEncoderConfig, DecodedPcmFrame, EncodedPacket, ExtractedSample,
    ExtractorTrackInfo, MediaError, MuxerTrackConfig, VideoCodec,
};

pub(crate) struct AudioEncoder;

impl AudioEncoder {
    pub(crate) fn new_aac(_config: AudioEncoderConfig) -> Result<Self, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn codec_specific_data(&self) -> &[u8] {
        &[]
    }

    #[allow(dead_code)]
    pub(crate) fn frame_size(&self) -> usize {
        1024
    }

    pub(crate) fn push_pcm_s16(
        &mut self,
        _pcm_bytes: &[u8],
        _pts_us: i64,
    ) -> Result<Vec<EncodedPacket>, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn flush(&mut self) -> Result<Vec<EncodedPacket>, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }
}

pub(crate) struct MediaMuxerWriter;

impl MediaMuxerWriter {
    pub(crate) fn create_mp4<W: Write + Seek + 'static>(_sink: W) -> Result<Self, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn add_audio_track(
        &mut self,
        _config: &MuxerTrackConfig,
    ) -> Result<i32, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn start(&mut self) -> Result<(), MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn write_sample(
        &mut self,
        _track_index: i32,
        _bytes: &[u8],
        _pts_us: i64,
        _is_keyframe: bool,
    ) -> Result<(), MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn stop(&mut self) -> Result<(), MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }
}

pub(crate) struct MediaExtractorReader;

impl MediaExtractorReader {
    pub(crate) fn open<R: Read + Seek + 'static>(_source: R) -> Result<Self, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn tracks(&self) -> &[ExtractorTrackInfo] {
        &[]
    }

    pub(crate) fn select_track(&mut self, _index: i32) -> Result<(), MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn unselect_track(&mut self, _index: i32) -> Result<(), MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn current_sample(&self) -> Option<&ExtractedSample> {
        None
    }

    pub(crate) fn advance(&mut self) -> Result<bool, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn seek_to(&mut self, _time_us: i64, _mode: i32) -> Result<(), MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }
}

pub(crate) struct AudioDecoder;

impl AudioDecoder {
    pub(crate) fn new(_config: &AudioDecoderConfig) -> Result<Self, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn decode_packet(
        &mut self,
        _bytes: &[u8],
        _pts_us: i64,
    ) -> Result<Vec<DecodedPcmFrame>, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn flush_eos(&mut self) -> Result<Vec<DecodedPcmFrame>, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn reset_buffers(&mut self) {}
}

impl VideoCodec {
    pub(crate) fn is_available(self) -> bool {
        false
    }
}

pub(crate) struct VideoDecoder;

impl VideoDecoder {
    pub(crate) fn new(_codec: VideoCodec, _csd: &[u8]) -> Result<Self, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn decode(
        &mut self,
        _bytes: Vec<u8>,
        _pts_us: i64,
    ) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn decode_codec_config(&mut self, _bytes: Vec<u8>) -> Result<(), MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn finish(&mut self) -> Result<Vec<DecodedVideoFrame>, MediaError> {
        Err(MediaError::new(
            "media-ffmpeg backend is disabled on this target",
        ))
    }

    pub(crate) fn flush(&mut self) {}
}

pub(crate) enum DecodedVideoFrame {}

impl DecodedVideoFrame {
    pub(crate) fn width(&self) -> u32 {
        match *self {}
    }

    pub(crate) fn height(&self) -> u32 {
        match *self {}
    }

    pub(crate) fn pts_us(&self) -> i64 {
        match *self {}
    }

    pub(crate) fn to_rgba(
        &self,
        _: (u32, u32),
        _: (u32, u32),
    ) -> Result<(u32, u32, Vec<u8>), MediaError> {
        match *self {}
    }
}

#[cfg(windows)]
impl DecodedVideoFrame {
    pub(crate) fn chip(&self) -> Option<windows::Win32::Graphics::Direct3D11::ID3D11Device> {
        match *self {}
    }

    pub(crate) fn rgba_size(&self, _: (u32, u32), _: (u32, u32)) -> (u32, u32) {
        match *self {}
    }

    pub(crate) fn draw(
        &self,
        _: (u32, u32),
        _: &windows::Win32::Graphics::Direct3D11::ID3D11Texture2D,
    ) -> windows::core::Result<()> {
        match *self {}
    }
}
