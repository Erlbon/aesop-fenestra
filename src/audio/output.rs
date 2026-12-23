use std::collections::HashMap;
#[cfg(all(feature = "audio", not(target_family = "wasm")))]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
#[cfg(all(feature = "audio", not(target_family = "wasm")))]
use std::time::Duration;
#[cfg(not(target_family = "wasm"))]
use std::time::Instant;

use super::decode::{DecodedClip, ProbedAudioStream};
use super::mixer::{AudioCommand, AudioMixer};
use super::ring::{CommandQueue, PcmRingBuffer, VoiceStatus};
use super::stream::StreamDecoderPool;

const COMMAND_QUEUE_CAPACITY: usize = 1024;
const STREAM_RING_DIVISOR: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioBackendKind {
    Auto,
    Cpal,
    Null,
}

impl AudioBackendKind {
    pub(crate) fn from_env() -> Self {
        match std::env::var("AESOP_FENESTRA_AUDIO_BACKEND")
            .ok()
            .as_deref()
            .map(str::trim)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("null" | "none" | "silent" | "off") => return Self::Null,
            Some("cpal" | "host") => return Self::Cpal,
            _ => {}
        }
        if cfg!(test) {
            return Self::Null;
        }
        if let Ok(v) = std::env::var("AESOP_FENESTRA_HEADLESS") {
            if v == "1" || v.eq_ignore_ascii_case("true") {
                return Self::Null;
            }
        }
        Self::Auto
    }
}

struct VoiceHandle {
    status: Arc<VoiceStatus>,
    ring: Option<Arc<PcmRingBuffer>>,
    is_streaming: bool,
    sample_rate: u32,
    channels: u16,
    ring_frames: usize,
    duration_ms: u32,
    looping: bool,
    #[cfg(not(target_family = "wasm"))]
    silent_play_started: Option<Instant>,
    silent_base_ms: u32,
}

impl VoiceHandle {
    fn sync_silent_clock(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        if let Some(started) = self.silent_play_started {
            let elapsed = started.elapsed().as_millis().min(u128::from(u32::MAX)) as u32;
            let raw = self.silent_base_ms.saturating_add(elapsed);
            if self.duration_ms > 0 && raw >= self.duration_ms {
                if self.looping {
                    let wrapped = raw % self.duration_ms;
                    self.silent_base_ms = wrapped;
                    self.silent_play_started = Some(Instant::now());
                    self.status.position_ms.store(wrapped, Ordering::Release);
                } else {
                    self.silent_base_ms = self.duration_ms;
                    self.silent_play_started = None;
                    self.status
                        .position_ms
                        .store(self.duration_ms, Ordering::Release);
                    self.status.playing.store(false, Ordering::Release);
                    self.status.completed.store(true, Ordering::Release);
                }
            } else {
                self.status.position_ms.store(raw, Ordering::Release);
            }
        }
    }
}

pub(crate) struct AudioEngine {
    kind: AudioBackendKind,
    silent_wall_clock: bool,
    next_voice_id: AtomicU64,
    commands: Arc<CommandQueue<AudioCommand>>,
    voices: Mutex<HashMap<u64, VoiceHandle>>,
    streams: StreamDecoderPool,
    mixer: Arc<Mutex<AudioMixer>>,
    output_init: OnceLock<()>,
}

static SHARED_AUDIO_ENGINE: OnceLock<AudioEngine> = OnceLock::new();

pub(crate) fn shared_audio_engine() -> &'static AudioEngine {
    SHARED_AUDIO_ENGINE.get_or_init(|| AudioEngine::new(AudioBackendKind::from_env(), 48_000))
}

impl AudioEngine {
    pub(crate) fn new(kind: AudioBackendKind, sample_rate: u32) -> Self {
        let background_streams = kind != AudioBackendKind::Null && !cfg!(target_family = "wasm");
        let silent_wall_clock =
            kind == AudioBackendKind::Null && !cfg!(test) && !cfg!(target_family = "wasm");
        Self {
            kind,
            silent_wall_clock,
            next_voice_id: AtomicU64::new(1),
            commands: Arc::new(CommandQueue::new(COMMAND_QUEUE_CAPACITY)),
            voices: Mutex::new(HashMap::new()),
            streams: StreamDecoderPool::new(background_streams),
            mixer: Arc::new(Mutex::new(AudioMixer::new(sample_rate))),
            output_init: OnceLock::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn new_null(sample_rate: u32) -> Self {
        Self::new(AudioBackendKind::Null, sample_rate)
    }

    #[cfg(test)]
    pub(crate) fn render_stereo_frames(&self, frame_count: usize) -> Vec<f32> {
        self.streams.pump_all();
        let mut out = vec![0.0f32; frame_count * 2];
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.drain_commands(&self.commands);
            mixer.mix_interleaved_f32(&mut out, 2);
        }
        out
    }

    fn alloc_voice_id(&self) -> u64 {
        self.next_voice_id.fetch_add(1, Ordering::Relaxed)
    }

    fn push_command(&self, cmd: AudioCommand) {
        if !self.commands.push(cmd) {
            crate::trace::event("audio", "command queue full, dropping audio command");
        }
    }

    fn ensure_output_started(&self) {
        if self.kind == AudioBackendKind::Null {
            return;
        }
        self.output_init.get_or_init(|| {
            #[cfg(all(feature = "audio", not(target_family = "wasm")))]
            spawn_cpal_output_thread(Arc::clone(&self.mixer), Arc::clone(&self.commands));
            #[cfg(target_os = "emscripten")]
            unsafe {
                aesopfenestra_web_audio_start();
            }
        });
    }

    pub(crate) fn is_null_backend(&self) -> bool {
        self.kind == AudioBackendKind::Null || cfg!(target_family = "wasm")
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_clip(
        &self,
        clip: DecodedClip,
        stream_type: i32,
        left_volume: f32,
        right_volume: f32,
        loop_count: i32,
        rate: f32,
        playing: bool,
        auto_remove_on_end: bool,
    ) -> u64 {
        if playing {
            self.ensure_output_started();
        }
        let id = self.alloc_voice_id();
        let status = Arc::new(VoiceStatus::new(playing));
        let sample_rate = clip.sample_rate;
        let channels = clip.channels;
        if let Ok(mut voices) = self.voices.lock() {
            voices.retain(|_, h| h.status.alive.load(Ordering::Acquire));
            voices.insert(
                id,
                VoiceHandle {
                    status: Arc::clone(&status),
                    ring: None,
                    is_streaming: false,
                    sample_rate,
                    channels,
                    ring_frames: 0,
                    duration_ms: 0,
                    looping: loop_count != 0,
                    #[cfg(not(target_family = "wasm"))]
                    silent_play_started: None,
                    silent_base_ms: 0,
                },
            );
        }
        self.push_command(AudioCommand::SpawnClip {
            id,
            clip,
            stream_type,
            left_volume,
            right_volume,
            loop_count,
            rate,
            playing,
            auto_remove_on_end,
            status,
        });
        id
    }

    pub(crate) fn spawn_media_stream(
        &self,
        probed: ProbedAudioStream,
        stream_type: i32,
        left_volume: f32,
        right_volume: f32,
        looping: bool,
        playing: bool,
    ) -> Option<u64> {
        if playing {
            self.ensure_output_started();
        }
        let id = self.alloc_voice_id();
        let duration_ms = probed.duration_ms;
        let sample_rate = probed.sample_rate.max(8_000);
        let channels = probed.channels.clamp(1, 2);
        let ring_frames = (sample_rate as usize / STREAM_RING_DIVISOR).max(2048);
        let ring = Arc::new(PcmRingBuffer::new(sample_rate, channels, ring_frames));
        if !self
            .streams
            .register(id, probed, Arc::clone(&ring), looping)
        {
            return None;
        }
        let status = Arc::new(VoiceStatus::new(playing));
        if let Ok(mut voices) = self.voices.lock() {
            voices.retain(|_, h| h.status.alive.load(Ordering::Acquire));
            voices.insert(
                id,
                VoiceHandle {
                    status: Arc::clone(&status),
                    ring: Some(Arc::clone(&ring)),
                    is_streaming: true,
                    sample_rate,
                    channels,
                    ring_frames,
                    duration_ms,
                    looping,
                    #[cfg(not(target_family = "wasm"))]
                    silent_play_started: (self.silent_wall_clock && playing).then(Instant::now),
                    silent_base_ms: 0,
                },
            );
        }
        self.push_command(AudioCommand::SpawnPcmStream {
            id,
            ring,
            stream_type,
            left_volume,
            right_volume,
            playing,
            auto_remove_on_end: false,
            base_position_ms: 0,
            status,
        });
        Some(id)
    }

    pub(crate) fn spawn_pcm_stream(
        &self,
        sample_rate: u32,
        channels: u16,
        stream_type: i32,
        min_frames: usize,
    ) -> u64 {
        let id = self.alloc_voice_id();
        let rate = sample_rate.max(8_000);
        let ch = channels.clamp(1, 2);
        let ring_frames = min_frames.max(rate as usize / 4);
        let ring = Arc::new(PcmRingBuffer::new(rate, ch, ring_frames));
        let status = Arc::new(VoiceStatus::new(false));
        if let Ok(mut voices) = self.voices.lock() {
            voices.retain(|_, h| h.status.alive.load(Ordering::Acquire));
            voices.insert(
                id,
                VoiceHandle {
                    status: Arc::clone(&status),
                    ring: Some(Arc::clone(&ring)),
                    is_streaming: false,
                    sample_rate: rate,
                    channels: ch,
                    ring_frames,
                    duration_ms: 0,
                    looping: false,
                    #[cfg(not(target_family = "wasm"))]
                    silent_play_started: None,
                    silent_base_ms: 0,
                },
            );
        }
        self.push_command(AudioCommand::SpawnPcmStream {
            id,
            ring,
            stream_type,
            left_volume: 1.0,
            right_volume: 1.0,
            playing: false,
            auto_remove_on_end: false,
            base_position_ms: 0,
            status,
        });
        id
    }

    fn voice_ring(&self, voice_id: u64) -> Option<Arc<PcmRingBuffer>> {
        self.voices
            .lock()
            .ok()?
            .get(&voice_id)
            .and_then(|h| h.ring.clone())
    }

    pub(crate) fn push_pcm_i16(&self, voice_id: u64, samples: &[i16]) -> usize {
        self.voice_ring(voice_id)
            .map(|ring| ring.push_i16(samples))
            .unwrap_or(0)
    }

    pub(crate) fn push_pcm_u8(&self, voice_id: u64, samples: &[u8]) -> usize {
        self.voice_ring(voice_id)
            .map(|ring| ring.push_u8(samples))
            .unwrap_or(0)
    }

    pub(crate) fn flush_pcm(&self, voice_id: u64) {
        let new_ring = {
            let Ok(mut voices) = self.voices.lock() else {
                return;
            };
            let Some(handle) = voices.get_mut(&voice_id) else {
                return;
            };
            if handle.ring.is_none() || handle.is_streaming {
                return;
            }
            let fresh = Arc::new(PcmRingBuffer::new(
                handle.sample_rate,
                handle.channels,
                handle.ring_frames,
            ));
            handle.ring = Some(Arc::clone(&fresh));
            handle.status.position_ms.store(0, Ordering::Release);
            fresh
        };
        self.push_command(AudioCommand::ReplacePcmRing {
            voice_id,
            ring: new_ring,
            base_position_ms: 0,
        });
    }

    pub(crate) fn set_playing(&self, voice_id: u64, playing: bool) {
        if playing {
            self.ensure_output_started();
        }
        let mut restart_stream = false;
        if let Ok(mut voices) = self.voices.lock() {
            if let Some(handle) = voices.get_mut(&voice_id) {
                if self.silent_wall_clock {
                    handle.sync_silent_clock();
                }
                if playing && handle.is_streaming && handle.status.completed.load(Ordering::Acquire)
                {
                    restart_stream = true;
                }
                handle.status.playing.store(playing, Ordering::Release);
                if playing {
                    handle.status.completed.store(false, Ordering::Release);
                    #[cfg(not(target_family = "wasm"))]
                    if self.silent_wall_clock {
                        if restart_stream {
                            handle.silent_base_ms = 0;
                        }
                        if handle.silent_play_started.is_none() {
                            handle.silent_play_started = Some(Instant::now());
                        }
                    }
                } else {
                    #[cfg(not(target_family = "wasm"))]
                    if self.silent_wall_clock {
                        handle.silent_base_ms = handle.status.position_ms.load(Ordering::Acquire);
                        handle.silent_play_started = None;
                    }
                }
            }
        }
        if restart_stream {
            self.seek_ms(voice_id, 0);
        }
        self.push_command(AudioCommand::SetPlaying { voice_id, playing });
    }

    pub(crate) fn set_volume(&self, voice_id: u64, left: f32, right: f32) {
        self.push_command(AudioCommand::SetVolume {
            voice_id,
            left,
            right,
        });
    }

    pub(crate) fn set_loop(&self, voice_id: u64, loop_count: i32) {
        let is_streaming = self
            .voices
            .lock()
            .ok()
            .and_then(|v| v.get(&voice_id).map(|h| h.is_streaming))
            .unwrap_or(false);
        if is_streaming {
            self.streams.set_looping(voice_id, loop_count != 0);
        } else {
            self.push_command(AudioCommand::SetLoop {
                voice_id,
                loop_count,
            });
        }
    }

    pub(crate) fn set_rate(&self, voice_id: u64, rate: f32) {
        self.push_command(AudioCommand::SetRate { voice_id, rate });
    }

    pub(crate) fn set_voice_stream_type(&self, voice_id: u64, stream_type: i32) {
        self.push_command(AudioCommand::SetVoiceStreamType {
            voice_id,
            stream_type,
        });
    }

    pub(crate) fn set_stream_gain(&self, stream_type: i32, gain: f32) {
        self.push_command(AudioCommand::SetStreamGain { stream_type, gain });
    }

    pub(crate) fn seek_ms(&self, voice_id: u64, position_ms: u32) {
        let stream_swap = {
            let Ok(mut voices) = self.voices.lock() else {
                return;
            };
            let Some(handle) = voices.get_mut(&voice_id) else {
                return;
            };
            handle
                .status
                .position_ms
                .store(position_ms, Ordering::Release);
            handle.status.completed.store(false, Ordering::Release);
            if self.silent_wall_clock {
                handle.silent_base_ms = position_ms;
                #[cfg(not(target_family = "wasm"))]
                if handle.silent_play_started.is_some() {
                    handle.silent_play_started = Some(Instant::now());
                }
            }
            if handle.is_streaming {
                let fresh = Arc::new(PcmRingBuffer::new(
                    handle.sample_rate,
                    handle.channels,
                    handle.ring_frames,
                ));
                handle.ring = Some(Arc::clone(&fresh));
                Some(fresh)
            } else {
                None
            }
        };
        if let Some(new_ring) = stream_swap {
            self.streams
                .seek_ms(voice_id, position_ms, Arc::clone(&new_ring));
            self.push_command(AudioCommand::ReplacePcmRing {
                voice_id,
                ring: new_ring,
                base_position_ms: position_ms,
            });
        } else {
            self.push_command(AudioCommand::SeekMs {
                voice_id,
                position_ms,
            });
        }
    }

    pub(crate) fn position_ms(&self, voice_id: u64) -> u32 {
        self.voices
            .lock()
            .ok()
            .and_then(|mut v| {
                v.get_mut(&voice_id).map(|h| {
                    if self.silent_wall_clock {
                        h.sync_silent_clock();
                    }
                    h.status.position_ms.load(Ordering::Acquire)
                })
            })
            .unwrap_or(0)
    }

    pub(crate) fn is_playing(&self, voice_id: u64) -> bool {
        self.voices
            .lock()
            .ok()
            .and_then(|mut v| {
                v.get_mut(&voice_id).map(|h| {
                    if self.silent_wall_clock {
                        h.sync_silent_clock();
                    }
                    h.status.playing.load(Ordering::Acquire)
                })
            })
            .unwrap_or(false)
    }

    pub(crate) fn is_voice_alive(&self, voice_id: u64) -> bool {
        self.voices
            .lock()
            .ok()
            .and_then(|v| {
                v.get(&voice_id)
                    .map(|h| h.status.alive.load(Ordering::Acquire))
            })
            .unwrap_or(false)
    }

    pub(crate) fn take_completed(&self, voice_id: u64) -> bool {
        self.voices
            .lock()
            .ok()
            .and_then(|mut v| {
                v.get_mut(&voice_id).map(|h| {
                    if self.silent_wall_clock {
                        h.sync_silent_clock();
                    }
                    h.status.completed.swap(false, Ordering::AcqRel)
                })
            })
            .unwrap_or(false)
    }

    pub(crate) fn remove_voice(&self, voice_id: u64) {
        self.streams.remove(voice_id);
        if let Ok(mut voices) = self.voices.lock() {
            if let Some(handle) = voices.remove(&voice_id) {
                handle.status.playing.store(false, Ordering::Release);
                handle.status.alive.store(false, Ordering::Release);
            }
        }
        self.push_command(AudioCommand::RemoveVoice { voice_id });
    }
}

#[cfg(target_os = "emscripten")]
extern "C" {
    fn aesopfenestra_web_audio_start();
}

#[cfg(target_os = "emscripten")]
#[no_mangle]
pub extern "C" fn aesopfenestra_web_audio_set_sample_rate(sample_rate: u32) {
    let engine = shared_audio_engine();
    if let Ok(mut mixer) = engine.mixer.lock() {
        mixer.set_output_sample_rate(sample_rate);
    }
}

#[cfg(target_os = "emscripten")]
#[no_mangle]
pub extern "C" fn aesopfenestra_web_audio_mix(out_ptr: *mut f32, frame_count: u32) {
    if out_ptr.is_null() || frame_count == 0 {
        return;
    }
    let engine = shared_audio_engine();
    engine.streams.pump_all();
    let sample_count = (frame_count as usize).saturating_mul(2);
    let out = unsafe { std::slice::from_raw_parts_mut(out_ptr, sample_count) };
    if let Ok(mut mixer) = engine.mixer.lock() {
        mixer.drain_commands(&engine.commands);
        mixer.mix_interleaved_f32(out, 2);
    } else {
        out.fill(0.0);
    }
}

#[cfg(all(feature = "audio", not(target_family = "wasm")))]
fn spawn_cpal_output_thread(
    mixer: Arc<Mutex<AudioMixer>>,
    commands: Arc<CommandQueue<AudioCommand>>,
) {
    let _ = std::thread::Builder::new()
        .name("aesopfenestra-audio".to_owned())
        .spawn(move || {
            use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

            let supervisor = std::thread::current();
            let needs_rebuild = Arc::new(AtomicBool::new(false));
            let mut consecutive_failures = 0u32;

            loop {
                needs_rebuild.store(false, Ordering::Release);
                let host = cpal::default_host();
                let Some(device) = host.default_output_device() else {
                    crate::trace::event("audio", "cpal: no default output device");
                    consecutive_failures += 1;
                    if consecutive_failures >= 5 {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                };
                let Ok(config) = device.default_output_config() else {
                    crate::trace::event("audio", "cpal: failed to query default output config");
                    consecutive_failures += 1;
                    if consecutive_failures >= 5 {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                };

                let sample_rate = config.sample_rate().0;
                let channels = usize::from(config.channels());
                let sample_format = config.sample_format();
                if let Ok(mut m) = mixer.lock() {
                    m.set_output_sample_rate(sample_rate);
                }
                crate::trace::event(
                    "audio",
                    format!("cpal: opened output rate={sample_rate}Hz ch={channels} fmt={sample_format:?}"),
                );

                let stream_config: cpal::StreamConfig = config.clone().into();
                let rebuild_flag = Arc::clone(&needs_rebuild);
                let wake_thread = supervisor.clone();
                let err_fn = move |err: cpal::StreamError| {
                    crate::trace::event("audio", format!("cpal: stream error ({err}), rebuilding"));
                    rebuild_flag.store(true, Ordering::Release);
                    wake_thread.unpark();
                };

                let stream = build_cpal_stream(
                    &device,
                    &stream_config,
                    sample_format,
                    channels,
                    Arc::clone(&mixer),
                    Arc::clone(&commands),
                    err_fn,
                );

                let Some(stream) = stream else {
                    crate::trace::event(
                        "audio",
                        format!("cpal: failed to build stream for format {sample_format:?}"),
                    );
                    consecutive_failures += 1;
                    if consecutive_failures >= 5 {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(300));
                    continue;
                };

                if let Err(err) = stream.play() {
                    crate::trace::event("audio", format!("cpal: stream.play failed ({err})"));
                    drop(stream);
                    consecutive_failures += 1;
                    if consecutive_failures >= 5 {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(300));
                    continue;
                }

                consecutive_failures = 0;
                while !needs_rebuild.load(Ordering::Acquire) {
                    std::thread::park();
                }
                drop(stream);
                std::thread::sleep(Duration::from_millis(150));
            }
        });
}

#[cfg(all(feature = "audio", not(target_family = "wasm")))]
fn build_cpal_stream<E>(
    device: &cpal::Device,
    stream_config: &cpal::StreamConfig,
    sample_format: cpal::SampleFormat,
    channels: usize,
    mixer: Arc<Mutex<AudioMixer>>,
    commands: Arc<CommandQueue<AudioCommand>>,
    err_fn: E,
) -> Option<cpal::Stream>
where
    E: FnMut(cpal::StreamError) + Send + 'static,
{
    use cpal::traits::DeviceTrait;

    let prealloc = 4096 * channels.max(1);
    match sample_format {
        cpal::SampleFormat::F32 => device
            .build_output_stream(
                stream_config,
                move |data: &mut [f32], _| {
                    if let Ok(mut m) = mixer.lock() {
                        m.drain_commands(&commands);
                        m.mix_interleaved_f32(data, channels);
                    }
                },
                err_fn,
                None,
            )
            .ok(),
        cpal::SampleFormat::I16 => {
            let mut scratch = vec![0.0f32; prealloc];
            device
                .build_output_stream(
                    stream_config,
                    move |data: &mut [i16], _| {
                        if scratch.len() < data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        let buf = &mut scratch[..data.len()];
                        if let Ok(mut m) = mixer.lock() {
                            m.drain_commands(&commands);
                            m.mix_interleaved_f32(buf, channels);
                        }
                        for (dst, &src) in data.iter_mut().zip(buf.iter()) {
                            *dst = (src * 32767.0) as i16;
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()
        }
        cpal::SampleFormat::U16 => {
            let mut scratch = vec![0.0f32; prealloc];
            device
                .build_output_stream(
                    stream_config,
                    move |data: &mut [u16], _| {
                        if scratch.len() < data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        let buf = &mut scratch[..data.len()];
                        if let Ok(mut m) = mixer.lock() {
                            m.drain_commands(&commands);
                            m.mix_interleaved_f32(buf, channels);
                        }
                        for (dst, &src) in data.iter_mut().zip(buf.iter()) {
                            *dst = ((src * 0.5 + 0.5) * 65535.0) as u16;
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()
        }
        cpal::SampleFormat::I32 => {
            let mut scratch = vec![0.0f32; prealloc];
            device
                .build_output_stream(
                    stream_config,
                    move |data: &mut [i32], _| {
                        if scratch.len() < data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        let buf = &mut scratch[..data.len()];
                        if let Ok(mut m) = mixer.lock() {
                            m.drain_commands(&commands);
                            m.mix_interleaved_f32(buf, channels);
                        }
                        for (dst, &src) in data.iter_mut().zip(buf.iter()) {
                            *dst = (f64::from(src) * 2_147_483_647.0) as i32;
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()
        }
        cpal::SampleFormat::F64 => {
            let mut scratch = vec![0.0f32; prealloc];
            device
                .build_output_stream(
                    stream_config,
                    move |data: &mut [f64], _| {
                        if scratch.len() < data.len() {
                            scratch.resize(data.len(), 0.0);
                        }
                        let buf = &mut scratch[..data.len()];
                        if let Ok(mut m) = mixer.lock() {
                            m.drain_commands(&commands);
                            m.mix_interleaved_f32(buf, channels);
                        }
                        for (dst, &src) in data.iter_mut().zip(buf.iter()) {
                            *dst = f64::from(src);
                        }
                    },
                    err_fn,
                    None,
                )
                .ok()
        }
        _ => None,
    }
}
