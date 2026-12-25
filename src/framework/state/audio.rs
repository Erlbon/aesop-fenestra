use crate::framework::reachability::{holds, holds_nothing, Holds, Pass};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use crate::audio::{shared_audio_engine, AudioCaptureStream, DecodedClip, ProbedAudioStream};
use crate::dex_interpreter::DexValue;
use crate::framework::android::view::surface_view::SurfaceTarget;
use crate::framework::android::view::video_layer::VideoScaling;
use crate::media::{
    AudioDecoder, AudioDecoderConfig, AudioEncoder, AudioEncoderConfig, DecodedVideoFrame,
    MediaExtractorReader, MediaMuxerWriter, VideoCodec, VideoWorker,
};

pub(crate) const STREAM_VOICE_CALL: i32 = 0;
pub(crate) const STREAM_SYSTEM: i32 = 1;
pub(crate) const STREAM_RING: i32 = 2;
pub(crate) const STREAM_MUSIC: i32 = 3;
pub(crate) const STREAM_ALARM: i32 = 4;
pub(crate) const STREAM_NOTIFICATION: i32 = 5;

pub(crate) const ENCODING_PCM_16BIT: i32 = 2;
pub(crate) const ENCODING_PCM_8BIT: i32 = 3;

pub(crate) const MODE_STREAM: i32 = 1;

#[derive(Debug, Clone, Copy)]
pub(crate) struct AudioFormatConfig {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
    pub(crate) encoding: i32,
}

impl Default for AudioFormatConfig {
    fn default() -> Self {
        Self {
            sample_rate: 44_100,
            channels: 2,
            encoding: ENCODING_PCM_16BIT,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AudioTrackBuilderConfig {
    pub(crate) format: AudioFormatConfig,
    pub(crate) stream_type: i32,
    pub(crate) buffer_size_bytes: usize,
    pub(crate) mode: i32,
}

impl Default for AudioTrackBuilderConfig {
    fn default() -> Self {
        Self {
            format: AudioFormatConfig::default(),
            stream_type: STREAM_MUSIC,
            buffer_size_bytes: 0,
            mode: MODE_STREAM,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct AudioTrackEntry {
    pub(crate) format: AudioFormatConfig,
    pub(crate) voice_id: u64,
    pub(crate) mode: i32,
    pub(crate) playing: bool,
    pub(crate) paused: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SoundPoolBuilderConfig {
    pub(crate) max_streams: usize,
    pub(crate) stream_type: i32,
}

impl Default for SoundPoolBuilderConfig {
    fn default() -> Self {
        Self {
            max_streams: 1,
            stream_type: STREAM_MUSIC,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SoundPoolStream {
    pub(crate) voice_id: u64,
    pub(crate) priority: i32,
    pub(crate) order: u64,
    pub(crate) paused: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct SoundPoolEntry {
    pub(crate) max_streams: usize,
    pub(crate) stream_type: i32,
    pub(crate) next_sound_id: i32,
    pub(crate) next_stream_id: i32,
    pub(crate) next_play_order: u64,
    pub(crate) clips: HashMap<i32, DecodedClip>,
    pub(crate) streams: HashMap<i32, SoundPoolStream>,
    pub(crate) on_load_complete_listener: Option<DexValue>,
    pub(crate) auto_paused_streams: Vec<i32>,
}

impl Default for SoundPoolEntry {
    fn default() -> Self {
        Self {
            max_streams: 1,
            stream_type: STREAM_MUSIC,
            next_sound_id: 1,
            next_stream_id: 1,
            next_play_order: 1,
            clips: HashMap::new(),
            streams: HashMap::new(),
            on_load_complete_listener: None,
            auto_paused_streams: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct MediaPlayerEntry {
    pub(crate) receiver: Option<DexValue>,
    pub(crate) stream: Option<ProbedAudioStream>,
    pub(crate) stream_type: i32,
    pub(crate) voice_id: Option<u64>,
    pub(crate) playing: bool,
    pub(crate) looping: bool,
    pub(crate) left_volume: f32,
    pub(crate) right_volume: f32,
    pub(crate) position_ms: u32,
    pub(crate) on_prepared_listener: Option<DexValue>,
    pub(crate) on_completion_listener: Option<DexValue>,
    pub(crate) on_error_listener: Option<DexValue>,
    pub(crate) on_seek_complete_listener: Option<DexValue>,
}

impl Default for MediaPlayerEntry {
    fn default() -> Self {
        Self {
            receiver: None,
            stream: None,
            stream_type: STREAM_MUSIC,
            voice_id: None,
            playing: false,
            looping: false,
            left_volume: 1.0,
            right_volume: 1.0,
            position_ms: 0,
            on_prepared_listener: None,
            on_completion_listener: None,
            on_error_listener: None,
            on_seek_complete_listener: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MediaCodecState {
    Uninitialized,
    Configured,
    Executing,
    Flushed,
    Error,
    Released,
}

pub(crate) struct MediaCodecQueuedOutput {
    pub(crate) bytes: Vec<u8>,
    pub(crate) presentation_time_us: i64,
    pub(crate) flags: i32,
    pub(crate) frame: Option<DecodedVideoFrame>,
}

#[derive(Debug, Clone)]
pub(crate) struct CodecCallback {
    pub(crate) handler: DexValue,
    pub(crate) callback: DexValue,
}

pub(crate) struct VideoCodecSession {
    pub(crate) codec: VideoCodec,
    pub(crate) csd: Vec<u8>,
    pub(crate) target: SurfaceTarget,
    pub(crate) worker: Option<VideoWorker>,
    pub(crate) output_size: Option<(u32, u32)>,
    pub(crate) held_frames: HashMap<usize, DecodedVideoFrame>,
}

pub(crate) struct MediaCodecEntry {
    pub(crate) mime_type: String,
    pub(crate) is_encoder: bool,
    pub(crate) state: MediaCodecState,
    pub(crate) format: Option<DexValue>,
    pub(crate) output_format: Option<DexValue>,
    pub(crate) encoder_config: Option<AudioEncoderConfig>,
    pub(crate) encoder: Option<AudioEncoder>,
    pub(crate) decoder_config: Option<AudioDecoderConfig>,
    pub(crate) decoder: Option<AudioDecoder>,
    pub(crate) output_format_emitted: bool,
    pub(crate) input_eos: bool,
    pub(crate) pcm_encoding: i32,
    pub(crate) buffer_capacity: usize,
    pub(crate) last_pts_us: i64,
    pub(crate) input_buffers: Vec<DexValue>,
    pub(crate) output_buffers: Vec<DexValue>,
    pub(crate) free_input_slots: VecDeque<usize>,
    pub(crate) dequeued_input_slots: HashSet<usize>,
    pub(crate) free_output_slots: VecDeque<usize>,
    pub(crate) dequeued_output_slots: HashSet<usize>,
    pub(crate) queued_outputs: VecDeque<MediaCodecQueuedOutput>,
    pub(crate) callback: Option<CodecCallback>,
    pub(crate) video: Option<VideoCodecSession>,
    pub(crate) video_scaling: VideoScaling,
}

impl MediaCodecEntry {
    pub(crate) fn awaits_video_worker(&self) -> bool {
        let worker = self.video.as_ref().and_then(|video| video.worker.as_ref());
        self.state == MediaCodecState::Executing
            && worker.is_some_and(|worker| worker.has_news(!self.free_output_slots.is_empty()))
    }

    pub(crate) fn reset_buffers(&mut self) {
        self.queued_outputs.clear();
        self.input_eos = false;
        self.free_input_slots = (0..self.input_buffers.len()).collect();
        self.dequeued_input_slots.clear();
        self.free_output_slots = (0..self.output_buffers.len()).collect();
        self.dequeued_output_slots.clear();
        if let Some(video) = self.video.as_mut() {
            video.held_frames.clear();
        }
    }
}

pub(crate) struct MediaMuxerEntry {
    pub(crate) writer: Option<MediaMuxerWriter>,
    pub(crate) orientation_hint: i32,
    pub(crate) started: bool,
    pub(crate) stopped: bool,
    pub(crate) track_count: i32,
    pub(crate) sample_count: u64,
}

pub(crate) struct MediaExtractorEntry {
    pub(crate) reader: Option<MediaExtractorReader>,
    pub(crate) released: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct PlaybackStateData {
    pub(crate) state: i32,
    pub(crate) position: i64,
    pub(crate) buffered_position: i64,
    pub(crate) speed: f32,
    pub(crate) actions: i64,
    pub(crate) error_message: Option<DexValue>,
    pub(crate) update_time: i64,
    pub(crate) active_item_id: i64,
    pub(crate) extras: Option<DexValue>,
    pub(crate) custom_actions: Vec<DexValue>,
}

impl Default for PlaybackStateData {
    fn default() -> Self {
        Self {
            state: 0,
            position: -1,
            buffered_position: 0,
            speed: 0.0,
            actions: 0,
            error_message: None,
            update_time: 0,
            active_item_id: -1,
            extras: None,
            custom_actions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct MediaSessionEntry {
    pub(crate) token: DexValue,
    pub(crate) controller: DexValue,
    pub(crate) tag: String,
    pub(crate) active: bool,
    pub(crate) flags: i32,
    pub(crate) callback: Option<DexValue>,
    pub(crate) playback_state: Option<DexValue>,
    pub(crate) metadata: Option<DexValue>,
    pub(crate) session_activity: Option<DexValue>,
    pub(crate) media_button_receiver: Option<DexValue>,
    pub(crate) extras: Option<DexValue>,
    pub(crate) controller_callbacks: Vec<DexValue>,
    pub(crate) released: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct AudioRecordBuilderConfig {
    pub(crate) audio_source: i32,
    pub(crate) format: Option<AudioFormatConfig>,
    pub(crate) buffer_size_bytes: usize,
}

pub(crate) struct AudioRecordEntry {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
    pub(crate) encoding: i32,
    pub(crate) buffer_size_bytes: usize,
    pub(crate) capture: Option<Arc<AudioCaptureStream>>,
    pub(crate) waiters: Vec<DexValue>,
    pub(crate) recording_callbacks: Vec<(DexValue, DexValue)>,
}

pub(crate) struct AudioState {
    pub(crate) attributes_streams: HashMap<String, i32>,
    pub(crate) formats: HashMap<String, AudioFormatConfig>,
    pub(crate) audio_track_builders: HashMap<String, AudioTrackBuilderConfig>,
    pub(crate) audio_tracks: HashMap<String, AudioTrackEntry>,
    pub(crate) audio_record_builders: HashMap<String, AudioRecordBuilderConfig>,
    pub(crate) audio_records: HashMap<String, AudioRecordEntry>,
    pub(crate) audio_record_inflight_reads: HashSet<(String, String)>,
    pub(crate) next_audio_session_id: i32,
    pub(crate) sound_pool_builders: HashMap<String, SoundPoolBuilderConfig>,
    pub(crate) sound_pools: HashMap<String, SoundPoolEntry>,
    pub(crate) media_players: HashMap<String, MediaPlayerEntry>,
    pub(crate) media_formats: HashMap<String, HashMap<String, DexValue>>,
    pub(crate) media_codecs: HashMap<String, MediaCodecEntry>,
    pub(crate) media_muxers: HashMap<String, MediaMuxerEntry>,
    pub(crate) media_extractors: HashMap<String, MediaExtractorEntry>,
    pub(crate) media_sessions: HashMap<String, MediaSessionEntry>,
    pub(crate) media_session_by_token: HashMap<String, String>,
    pub(crate) media_controller_to_session: HashMap<String, String>,
    pub(crate) media_transport_to_session: HashMap<String, String>,
    pub(crate) playback_states: HashMap<String, PlaybackStateData>,
    pub(crate) media_metadata: HashMap<String, HashMap<String, DexValue>>,
    pub(crate) stream_volumes: HashMap<i32, i32>,
    pub(crate) device_callbacks: Vec<DexValue>,
}

impl AudioState {
    // cite: frameworks-base AudioSystem.java#newAudioSessionId
    pub(crate) fn take_audio_session_id(&mut self) -> i32 {
        let id = self.next_audio_session_id;
        self.next_audio_session_id = id.wrapping_add(1).max(1);
        id
    }

    pub(crate) fn new() -> Self {
        Self {
            attributes_streams: HashMap::new(),
            formats: HashMap::new(),
            audio_track_builders: HashMap::new(),
            audio_tracks: HashMap::new(),
            audio_record_builders: HashMap::new(),
            audio_records: HashMap::new(),
            audio_record_inflight_reads: HashSet::new(),
            next_audio_session_id: 1,
            sound_pool_builders: HashMap::new(),
            sound_pools: HashMap::new(),
            media_players: HashMap::new(),
            media_formats: HashMap::new(),
            media_codecs: HashMap::new(),
            media_muxers: HashMap::new(),
            media_extractors: HashMap::new(),
            media_sessions: HashMap::new(),
            media_session_by_token: HashMap::new(),
            media_controller_to_session: HashMap::new(),
            media_transport_to_session: HashMap::new(),
            playback_states: HashMap::new(),
            media_metadata: HashMap::new(),
            stream_volumes: HashMap::new(),
            device_callbacks: Vec::new(),
        }
    }

    pub(crate) fn max_stream_volume(stream_type: i32) -> i32 {
        match stream_type {
            STREAM_VOICE_CALL => 5,
            STREAM_MUSIC => 15,
            _ => 7,
        }
    }

    fn default_stream_volume(stream_type: i32) -> i32 {
        match stream_type {
            STREAM_VOICE_CALL => 4,
            STREAM_MUSIC => 12,
            STREAM_ALARM => 6,
            STREAM_SYSTEM | STREAM_RING | STREAM_NOTIFICATION => 5,
            _ => (Self::max_stream_volume(stream_type) * 3) / 4,
        }
    }

    pub(crate) fn stream_volume(&self, stream_type: i32) -> i32 {
        self.stream_volumes
            .get(&stream_type)
            .copied()
            .unwrap_or_else(|| Self::default_stream_volume(stream_type))
    }

    pub(crate) fn set_stream_volume(&mut self, stream_type: i32, index: i32) -> f32 {
        let max_v = Self::max_stream_volume(stream_type).max(1);
        let clamped = index.clamp(0, max_v);
        self.stream_volumes.insert(stream_type, clamped);
        clamped as f32 / max_v as f32
    }
}

impl Drop for AudioState {
    fn drop(&mut self) {
        if self.audio_tracks.is_empty()
            && self.sound_pools.is_empty()
            && self.media_players.is_empty()
        {
            return;
        }
        let engine = shared_audio_engine();
        for track in self.audio_tracks.values() {
            engine.remove_voice(track.voice_id);
        }
        for pool in self.sound_pools.values() {
            for stream in pool.streams.values() {
                engine.remove_voice(stream.voice_id);
            }
        }
        for player in self.media_players.values() {
            if let Some(voice_id) = player.voice_id {
                engine.remove_voice(voice_id);
            }
        }
    }
}

holds!(SoundPoolEntry {
    on_load_complete_listener;
    max_streams, stream_type, next_sound_id, next_stream_id, next_play_order, clips, streams,
    auto_paused_streams,
});
holds!(MediaPlayerEntry {
    receiver, on_prepared_listener, on_completion_listener, on_error_listener,
    on_seek_complete_listener;
    stream, stream_type, voice_id, playing, looping, left_volume, right_volume, position_ms,
});
holds!(MediaMuxerEntry {
    writer;
    orientation_hint, started, stopped, track_count, sample_count,
});
holds!(MediaExtractorEntry { reader; released });
holds_nothing!(
    AudioDecoder,
    AudioEncoder,
    MediaExtractorReader,
    MediaMuxerWriter
);

impl Holds for SurfaceTarget {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::View(view_key) => view_key.held(numbers),
            Self::Texture => {}
        }
    }
}

holds!(CodecCallback { handler, callback; });
holds!(VideoCodecSession { target; codec, csd, worker, output_size, held_frames });
holds!(MediaCodecEntry {
    format, output_format, input_buffers, output_buffers, callback, video, encoder, decoder;
    mime_type, is_encoder, state, encoder_config, decoder_config,
    output_format_emitted, input_eos, pcm_encoding, buffer_capacity, last_pts_us,
    free_input_slots, dequeued_input_slots, free_output_slots, dequeued_output_slots,
    queued_outputs, video_scaling,
});
holds!(PlaybackStateData {
    error_message, extras, custom_actions;
    state, position, buffered_position, speed, actions, update_time, active_item_id,
});
holds!(MediaSessionEntry {
    token, controller, callback, playback_state, metadata, session_activity,
    media_button_receiver, extras, controller_callbacks;
    tag, active, flags, released,
});
holds!(AudioRecordEntry {
    waiters, recording_callbacks;
    sample_rate, channels, encoding, buffer_size_bytes, capture,
});

fn release_sound_pool(pool: &mut SoundPoolEntry) {
    for stream in pool.streams.values() {
        shared_audio_engine().remove_voice(stream.voice_id);
    }
}

fn release_media_player(player: &mut MediaPlayerEntry) {
    if let Some(voice_id) = player.voice_id {
        shared_audio_engine().remove_voice(voice_id);
    }
}

impl AudioState {
    // cite: frameworks-base AudioTrack.java#finalize
    // cite: frameworks-base SoundPool.java#finalize
    // cite: frameworks-base MediaPlayer.java#finalize
    // cite: frameworks-base MediaCodec.java#finalize
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            attributes_streams,
            formats,
            audio_track_builders,
            audio_tracks,
            audio_record_builders,
            audio_records,
            audio_record_inflight_reads,
            next_audio_session_id: _,
            sound_pool_builders,
            sound_pools,
            media_players,
            media_formats,
            media_codecs,
            media_muxers,
            media_extractors,
            media_sessions,
            media_session_by_token,
            media_controller_to_session,
            media_transport_to_session,
            playback_states,
            media_metadata,
            stream_volumes: _,
            device_callbacks,
        } = self;
        pass.roots(device_callbacks);
        pass.owned_plain(attributes_streams);
        pass.owned_plain(formats);
        pass.owned_plain(audio_track_builders);
        pass.owned_plain_with(audio_tracks, |track| {
            shared_audio_engine().remove_voice(track.voice_id);
        });
        pass.owned_plain(audio_record_builders);
        pass.owned(audio_records);
        pass.owned_keys(audio_record_inflight_reads);
        pass.owned_plain(sound_pool_builders);
        pass.release_dead(sound_pools, release_sound_pool);
        pass.owned(sound_pools);
        pass.release_dead(media_players, release_media_player);
        pass.owned(media_players);
        pass.owned(media_formats);
        pass.owned(media_codecs);
        pass.owned(media_muxers);
        pass.owned(media_extractors);
        pass.owned(media_sessions);
        pass.owned(media_session_by_token);
        pass.owned(media_controller_to_session);
        pass.owned(media_transport_to_session);
        pass.owned(playback_states);
        pass.owned(media_metadata);
    }
}
