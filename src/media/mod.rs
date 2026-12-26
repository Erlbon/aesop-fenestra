use std::fmt;

#[cfg(all(feature = "media-ffmpeg", not(target_family = "wasm")))]
mod ffmpeg;
#[cfg(all(feature = "media-ffmpeg", not(target_family = "wasm")))]
mod ffmpeg_video;
mod shown_video;
#[cfg(not(all(feature = "media-ffmpeg", not(target_family = "wasm"))))]
mod stub;
mod video_worker;
#[cfg(all(feature = "media-ffmpeg", not(target_family = "wasm")))]
mod yuv;

#[cfg(all(feature = "media-ffmpeg", not(target_family = "wasm")))]
pub(crate) use ffmpeg::{AudioDecoder, AudioEncoder, MediaExtractorReader, MediaMuxerWriter};
#[cfg(all(test, feature = "media-ffmpeg", not(target_family = "wasm")))]
pub(crate) use ffmpeg_video::h264_test_access_units;
#[cfg(all(feature = "media-ffmpeg", not(target_family = "wasm")))]
pub(crate) use ffmpeg_video::{DecodedVideoFrame, VideoDecoder};
#[cfg(windows)]
pub(crate) use shown_video::window::PictureQueue;
pub use shown_video::ShownVideo;
pub(crate) use shown_video::VideoPicture;
#[cfg(not(all(feature = "media-ffmpeg", not(target_family = "wasm"))))]
pub(crate) use stub::{
    AudioDecoder, AudioEncoder, DecodedVideoFrame, MediaExtractorReader, MediaMuxerWriter,
    VideoDecoder,
};
pub(crate) use video_worker::{VideoInput, VideoOutput, VideoWorker};

#[derive(Debug, Clone)]
pub(crate) struct MediaError(String);

impl MediaError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MediaError {}

#[cfg(windows)]
impl From<windows::core::Error> for MediaError {
    fn from(error: windows::core::Error) -> Self {
        Self::new(error.to_string())
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AudioEncoderConfig {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
    pub(crate) bit_rate: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct EncodedPacket {
    pub(crate) bytes: Vec<u8>,
    pub(crate) pts_us: i64,
    #[allow(dead_code)]
    pub(crate) dts_us: i64,
    #[allow(dead_code)]
    pub(crate) duration_us: i64,
    pub(crate) is_keyframe: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct MuxerTrackConfig {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
    pub(crate) bit_rate: u32,
    pub(crate) csd0: Vec<u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct ExtractorTrackInfo {
    pub(crate) track_index: i32,
    pub(crate) mime: String,
    pub(crate) is_audio: bool,
    pub(crate) sample_rate: i32,
    pub(crate) channels: i32,
    pub(crate) bit_rate: i32,
    pub(crate) duration_us: i64,
    pub(crate) max_input_size: i32,
    pub(crate) csd0: Vec<u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct ExtractedSample {
    pub(crate) track_index: i32,
    pub(crate) bytes: Vec<u8>,
    pub(crate) pts_us: i64,
    #[allow(dead_code)]
    pub(crate) duration_us: i64,
    pub(crate) is_sync: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct AudioDecoderConfig {
    pub(crate) mime: String,
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
    pub(crate) csd0: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VideoCodec {
    Avc,
    Hevc,
}

#[derive(Debug, Clone)]
pub(crate) struct DecodedPcmFrame {
    pub(crate) bytes: Vec<u8>,
    pub(crate) pts_us: i64,
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
}

#[cfg(all(
    test,
    feature = "media-ffmpeg",
    feature = "audio-decode",
    not(target_family = "wasm")
))]
mod tests {
    use std::io::{Cursor, Seek, SeekFrom, Write};
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::audio::{decode_audio_slice, SharedByteSlice};

    #[derive(Clone)]
    struct SharedCursor(Arc<Mutex<Cursor<Vec<u8>>>>);

    impl Write for SharedCursor {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(buf)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            self.0.lock().unwrap().flush()
        }
    }

    impl Seek for SharedCursor {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.0.lock().unwrap().seek(pos)
        }
    }

    fn run_aac_m4a_symphonia_roundtrip(sample_rate: u32, channels: u16, bit_rate: u32) {
        let mut encoder = AudioEncoder::new_aac(AudioEncoderConfig {
            sample_rate,
            channels,
            bit_rate,
        })
        .expect("AAC encoder should initialize");
        assert!(
            encoder.codec_specific_data().len() >= 2,
            "AAC encoder should expose AudioSpecificConfig csd-0"
        );
        assert_eq!(encoder.frame_size(), 1024);

        let total_frames = (sample_rate / 2) as usize;
        let mut pcm_bytes = Vec::with_capacity(total_frames * usize::from(channels) * 2);
        for i in 0..total_frames {
            let t = (i as f32) / (sample_rate as f32);
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.6;
            let sample = (s * 32767.0).round() as i16;
            for _ in 0..channels {
                pcm_bytes.extend_from_slice(&sample.to_le_bytes());
            }
        }

        let shared = SharedCursor(Arc::new(Mutex::new(Cursor::new(Vec::new()))));
        let mut muxer = MediaMuxerWriter::create_mp4(shared.clone()).expect("MP4 muxer create");
        let track = muxer
            .add_audio_track(&MuxerTrackConfig {
                sample_rate,
                channels,
                bit_rate,
                csd0: encoder.codec_specific_data().to_vec(),
            })
            .expect("add AAC track");
        assert_eq!(track, 0);
        muxer.start().expect("muxer start");

        let frame_bytes = usize::from(channels) * 2;
        let chunk_bytes = 320 * frame_bytes;
        let mut frames_sent = 0usize;
        let mut packet_count = 0usize;
        for chunk in pcm_bytes.chunks(chunk_bytes) {
            let pts_us = ((frames_sent as i64) * 1_000_000) / i64::from(sample_rate);
            let packets = encoder.push_pcm_s16(chunk, pts_us).expect("encode chunk");
            for pkt in packets {
                muxer
                    .write_sample(track, &pkt.bytes, pkt.pts_us, pkt.is_keyframe)
                    .expect("write encoded packet");
                packet_count += 1;
            }
            frames_sent += chunk.len() / frame_bytes;
        }
        for pkt in encoder.flush().expect("flush encoder") {
            muxer
                .write_sample(track, &pkt.bytes, pkt.pts_us, pkt.is_keyframe)
                .expect("write flushed packet");
            packet_count += 1;
        }
        assert!(packet_count > 0, "expected encoded AAC packets");
        muxer.stop().expect("muxer stop");
        drop(muxer);

        let mp4_bytes = shared.0.lock().unwrap().get_ref().clone();
        assert!(mp4_bytes.len() > 256, "expected non-empty M4A output");

        let decoded = decode_audio_slice(SharedByteSlice::from_vec(mp4_bytes), Some("m4a"))
            .expect("symphonia should decode FFmpeg-muxed M4A");
        assert_eq!(decoded.sample_rate, sample_rate);
        assert_eq!(decoded.channels, channels);
        let decoded_frames = decoded.samples.len() / usize::from(decoded.channels);
        assert!(
            decoded_frames >= total_frames * 3 / 4,
            "expected >= {} decoded frames, got {}",
            total_frames * 3 / 4,
            decoded_frames
        );
        let rms = (decoded
            .samples
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum::<f64>()
            / (decoded.samples.len().max(1) as f64))
            .sqrt();
        assert!(rms > 0.2, "expected audible 440Hz sine wave RMS, got {rms}");
    }

    // cite: frameworks-base MediaCodec.java#createEncoderByType, queueInputBuffer, dequeueOutputBuffer
    // cite: frameworks-base MediaMuxer.java#MediaMuxer, addTrack, start, writeSampleData, stop
    #[test]
    fn aac_encoder_and_mp4_muxer_mono_32khz_roundtrip_decodes_with_symphonia() {
        run_aac_m4a_symphonia_roundtrip(32_000, 1, 48_000);
    }

    // cite: frameworks-base MediaCodec.java#createEncoderByType, queueInputBuffer, dequeueOutputBuffer
    // cite: frameworks-base MediaMuxer.java#MediaMuxer, addTrack, start, writeSampleData, stop
    #[test]
    fn aac_encoder_and_mp4_muxer_stereo_44khz_roundtrip_decodes_with_symphonia() {
        run_aac_m4a_symphonia_roundtrip(44_100, 2, 128_000);
    }

    // cite: frameworks-base MediaExtractor.java#setDataSource, getTrackCount, getTrackFormat, selectTrack, readSampleData, advance, seekTo
    // cite: frameworks-base MediaCodec.java#createDecoderByType, configure, queueInputBuffer, dequeueOutputBuffer, flush
    #[test]
    fn aac_encode_mux_extract_decode_and_seek_roundtrip() {
        let sample_rate = 32_000u32;
        let channels = 1u16;
        let bit_rate = 48_000u32;

        let mut encoder = AudioEncoder::new_aac(AudioEncoderConfig {
            sample_rate,
            channels,
            bit_rate,
        })
        .expect("AAC encoder create");

        let total_frames = sample_rate as usize;
        let mut pcm_bytes = Vec::with_capacity(total_frames * 2);
        for i in 0..total_frames {
            let t = (i as f32) / (sample_rate as f32);
            let s = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.6;
            let sample = (s * 32767.0).round() as i16;
            pcm_bytes.extend_from_slice(&sample.to_le_bytes());
        }

        let shared = SharedCursor(Arc::new(Mutex::new(Cursor::new(Vec::new()))));
        let mut muxer = MediaMuxerWriter::create_mp4(shared.clone()).expect("MP4 muxer create");
        let track = muxer
            .add_audio_track(&MuxerTrackConfig {
                sample_rate,
                channels,
                bit_rate,
                csd0: encoder.codec_specific_data().to_vec(),
            })
            .expect("add AAC track");
        muxer.start().expect("muxer start");
        for (idx, chunk) in pcm_bytes.chunks(2048).enumerate() {
            let pts_us = ((idx as i64 * 1024) * 1_000_000) / i64::from(sample_rate);
            for pkt in encoder.push_pcm_s16(chunk, pts_us).expect("encode") {
                muxer
                    .write_sample(track, &pkt.bytes, pkt.pts_us, pkt.is_keyframe)
                    .expect("write sample");
            }
        }
        for pkt in encoder.flush().expect("flush encoder") {
            muxer
                .write_sample(track, &pkt.bytes, pkt.pts_us, pkt.is_keyframe)
                .expect("write flushed");
        }
        muxer.stop().expect("muxer stop");
        drop(muxer);

        let mp4_bytes = shared.0.lock().unwrap().get_ref().clone();
        let mut extractor =
            MediaExtractorReader::open(Cursor::new(mp4_bytes)).expect("extractor open");
        assert_eq!(extractor.tracks().len(), 1);
        let track_info = extractor.tracks()[0].clone();
        assert_eq!(track_info.mime, "audio/mp4a-latm");
        assert_eq!(track_info.sample_rate, sample_rate as i32);
        assert_eq!(track_info.channels, i32::from(channels));
        assert!(track_info.duration_us >= 800_000);
        assert!(track_info.csd0.len() >= 2);

        extractor.select_track(0).expect("select track");
        let mut decoder = AudioDecoder::new(&AudioDecoderConfig {
            mime: track_info.mime.clone(),
            sample_rate: track_info.sample_rate as u32,
            channels: track_info.channels as u16,
            csd0: track_info.csd0.clone(),
        })
        .expect("AAC decoder create");

        let mut decoded_pcm = Vec::new();
        let mut sample_count = 0usize;
        while let Some(sample) = extractor.current_sample() {
            assert_eq!(sample.track_index, 0);
            sample_count += 1;
            for frame in decoder
                .decode_packet(&sample.bytes, sample.pts_us)
                .expect("decode packet")
            {
                assert_eq!(frame.sample_rate, sample_rate);
                assert_eq!(frame.channels, channels);
                decoded_pcm.extend_from_slice(&frame.bytes);
            }
            if !extractor.advance().expect("advance") {
                break;
            }
        }
        for frame in decoder.flush_eos().expect("flush eos") {
            decoded_pcm.extend_from_slice(&frame.bytes);
        }
        assert!(sample_count >= 25);
        assert!(decoded_pcm.len() >= total_frames * 2 * 3 / 4);

        let samples: Vec<f64> = decoded_pcm
            .chunks_exact(2)
            .map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0)
            .collect();
        let rms = (samples.iter().map(|&x| x * x).sum::<f64>() / samples.len() as f64).sqrt();
        assert!(
            rms > 0.2,
            "expected audible decoded sine wave, got rms={rms}"
        );

        extractor.seek_to(500_000, 0).expect("seek to 500ms");
        decoder.reset_buffers();
        let seek_sample = extractor.current_sample().expect("sample after seek");
        assert!(seek_sample.pts_us <= 550_000);
        let after_seek = decoder
            .decode_packet(&seek_sample.bytes, seek_sample.pts_us)
            .expect("decode after seek");
        assert!(!after_seek.is_empty());
    }
}
