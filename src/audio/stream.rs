use std::sync::{Arc, Mutex};
#[cfg(all(feature = "audio-decode", not(target_family = "wasm")))]
use std::sync::{Condvar, OnceLock};
#[cfg(all(feature = "audio-decode", not(target_family = "wasm")))]
use std::time::Duration;

use super::decode::{ProbedAudioStream, SharedByteSlice};
use super::ring::PcmRingBuffer;

#[cfg(feature = "audio-decode")]
struct StreamDecoderEntry {
    voice_id: u64,
    source: SharedByteSlice,
    hint_ext: Option<String>,
    ring: Arc<PcmRingBuffer>,
    looping: bool,
    eof_reached: bool,
    opened: super::decode::OpenedStreamDecoder,
    sample_buf: Option<symphonia::core::audio::SampleBuffer<f32>>,
    pending: Vec<f32>,
    pending_offset: usize,
}

#[cfg(feature = "audio-decode")]
impl StreamDecoderEntry {
    fn new(
        voice_id: u64,
        probed: ProbedAudioStream,
        ring: Arc<PcmRingBuffer>,
        looping: bool,
    ) -> Option<Self> {
        let opened =
            super::decode::open_stream_decoder(probed.source.clone(), probed.hint_ext.as_deref())
                .ok()?;
        let mut entry = Self {
            voice_id,
            source: probed.source,
            hint_ext: probed.hint_ext,
            ring,
            looping,
            eof_reached: false,
            opened,
            sample_buf: None,
            pending: Vec::new(),
            pending_offset: 0,
        };
        entry.refill();
        Some(entry)
    }

    fn flush_pending(&mut self) -> bool {
        if self.pending_offset < self.pending.len() {
            let written = self.ring.push_f32(&self.pending[self.pending_offset..]);
            self.pending_offset += written;
            if self.pending_offset >= self.pending.len() {
                self.pending.clear();
                self.pending_offset = 0;
            } else {
                return false;
            }
        }
        true
    }

    fn rewind_to_start(&mut self) -> bool {
        use symphonia::core::formats::{SeekMode, SeekTo};
        use symphonia::core::units::Time;

        self.pending.clear();
        self.pending_offset = 0;
        let seek_ok = self
            .opened
            .format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::new(0, 0.0),
                    track_id: Some(self.opened.track_id),
                },
            )
            .is_ok();
        if seek_ok {
            self.opened.decoder.reset();
            self.eof_reached = false;
            return true;
        }
        if let Ok(reopened) =
            super::decode::open_stream_decoder(self.source.clone(), self.hint_ext.as_deref())
        {
            self.opened = reopened;
            self.sample_buf = None;
            self.eof_reached = false;
            return true;
        }
        false
    }

    fn seek_ms(&mut self, position_ms: u32, new_ring: Arc<PcmRingBuffer>) {
        use symphonia::core::formats::{SeekMode, SeekTo};
        use symphonia::core::units::Time;

        self.ring = new_ring;
        self.pending.clear();
        self.pending_offset = 0;
        self.eof_reached = false;

        let secs = u64::from(position_ms / 1000);
        let frac = f64::from(position_ms % 1000) / 1000.0;
        match self.opened.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time: Time::new(secs, frac),
                track_id: Some(self.opened.track_id),
            },
        ) {
            Ok(seeked) => {
                self.opened.decoder.reset();
                let delta = seeked.required_ts.saturating_sub(seeked.actual_ts);
                if delta > 0 {
                    self.skip_decoded_frames(delta as usize);
                }
            }
            Err(_) => {
                if self.rewind_to_start() && position_ms > 0 {
                    let skip_frames =
                        (u64::from(position_ms) * u64::from(self.opened.sample_rate)) / 1000;
                    self.skip_decoded_frames(skip_frames as usize);
                }
            }
        }
        self.refill();
    }

    fn skip_decoded_frames(&mut self, mut remaining_frames: usize) {
        use symphonia::core::errors::Error;

        while remaining_frames > 0 {
            let packet = match self.opened.format.next_packet() {
                Ok(p) => p,
                Err(Error::ResetRequired) => {
                    self.opened.decoder.reset();
                    continue;
                }
                Err(_) => {
                    self.eof_reached = true;
                    self.ring.set_eof(true);
                    return;
                }
            };
            if packet.track_id() != self.opened.track_id {
                continue;
            }
            let decoded = match self.opened.decoder.decode(&packet) {
                Ok(d) => d,
                Err(Error::DecodeError(_)) => continue,
                Err(_) => return,
            };
            let frames = decoded.frames();
            if frames <= remaining_frames {
                remaining_frames -= frames;
                continue;
            }
            let spec = *decoded.spec();
            let src_channels = spec.channels.count().max(1);
            let mut buf =
                symphonia::core::audio::SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            buf.copy_interleaved_ref(decoded);
            let mut tmp = Vec::new();
            super::decode::append_downmixed_samples(buf.samples(), src_channels, &mut tmp);
            let out_ch = usize::from(self.ring.channels());
            let skip_samples = (remaining_frames * out_ch).min(tmp.len());
            self.pending.extend_from_slice(&tmp[skip_samples..]);
            self.pending_offset = 0;
            return;
        }
    }

    fn refill(&mut self) {
        use symphonia::core::audio::SampleBuffer;
        use symphonia::core::errors::Error;

        if self.eof_reached {
            return;
        }
        if !self.flush_pending() {
            return;
        }
        let min_chunk = usize::from(self.ring.channels()) * 256;
        let mut loop_rewinds = 0u32;

        while self.ring.available_write() >= min_chunk {
            let packet = match self.opened.format.next_packet() {
                Ok(packet) => packet,
                Err(Error::ResetRequired) => {
                    self.opened.decoder.reset();
                    continue;
                }
                Err(_) => {
                    if self.looping && loop_rewinds < 2 && self.rewind_to_start() {
                        loop_rewinds += 1;
                        continue;
                    }
                    self.eof_reached = true;
                    self.ring.set_eof(true);
                    break;
                }
            };
            if packet.track_id() != self.opened.track_id {
                continue;
            }
            let decoded = match self.opened.decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(Error::DecodeError(_)) => continue,
                Err(_) => {
                    self.eof_reached = true;
                    self.ring.set_eof(true);
                    break;
                }
            };
            let spec = *decoded.spec();
            let src_channels = spec.channels.count().max(1);
            let capacity = decoded.capacity() as u64;
            let need_new_buf = self
                .sample_buf
                .as_ref()
                .map(|buf| buf.capacity() < decoded.frames() * src_channels)
                .unwrap_or(true);
            if need_new_buf {
                self.sample_buf = Some(SampleBuffer::<f32>::new(capacity, spec));
            }
            let Some(buf) = self.sample_buf.as_mut() else {
                continue;
            };
            buf.copy_interleaved_ref(decoded);
            self.pending.clear();
            self.pending_offset = 0;
            super::decode::append_downmixed_samples(buf.samples(), src_channels, &mut self.pending);
            if !self.flush_pending() {
                break;
            }
        }
    }
}

pub(crate) struct StreamDecoderPool {
    #[cfg(feature = "audio-decode")]
    entries: Arc<Mutex<Vec<StreamDecoderEntry>>>,
    #[cfg(all(feature = "audio-decode", not(target_family = "wasm")))]
    wake: Arc<Condvar>,
    #[cfg(all(feature = "audio-decode", not(target_family = "wasm")))]
    worker_started: OnceLock<()>,
    #[allow(dead_code)]
    background_worker: bool,
}

impl StreamDecoderPool {
    pub(crate) fn new(background_worker: bool) -> Self {
        Self {
            #[cfg(feature = "audio-decode")]
            entries: Arc::new(Mutex::new(Vec::new())),
            #[cfg(all(feature = "audio-decode", not(target_family = "wasm")))]
            wake: Arc::new(Condvar::new()),
            #[cfg(all(feature = "audio-decode", not(target_family = "wasm")))]
            worker_started: OnceLock::new(),
            background_worker,
        }
    }

    #[cfg(all(feature = "audio-decode", not(target_family = "wasm")))]
    fn ensure_worker_started(&self) {
        if !self.background_worker {
            return;
        }
        self.worker_started.get_or_init(|| {
            let entries = Arc::clone(&self.entries);
            let wake = Arc::clone(&self.wake);
            let _ = std::thread::Builder::new()
                .name("aesopfenestra-audio-decode".to_owned())
                .spawn(move || loop {
                    let mut guard = match entries.lock() {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                    if guard.is_empty() {
                        guard = match wake.wait(guard) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    } else {
                        let (g, _) = match wake.wait_timeout(guard, Duration::from_millis(10)) {
                            Ok(pair) => pair,
                            Err(_) => return,
                        };
                        guard = g;
                    }
                    for entry in guard.iter_mut() {
                        let threshold = entry.ring.capacity_samples() / 4;
                        if entry.ring.available_write() >= threshold {
                            entry.refill();
                        }
                    }
                });
        });
    }

    pub(crate) fn register(
        &self,
        voice_id: u64,
        probed: ProbedAudioStream,
        ring: Arc<PcmRingBuffer>,
        looping: bool,
    ) -> bool {
        #[cfg(feature = "audio-decode")]
        {
            let Some(entry) = StreamDecoderEntry::new(voice_id, probed, ring, looping) else {
                return false;
            };
            if let Ok(mut guard) = self.entries.lock() {
                guard.push(entry);
            }
            #[cfg(not(target_family = "wasm"))]
            {
                self.ensure_worker_started();
                self.wake.notify_one();
            }
            true
        }
        #[cfg(not(feature = "audio-decode"))]
        {
            let _ = (voice_id, probed, ring, looping, self.background_worker);
            false
        }
    }

    pub(crate) fn set_looping(&self, voice_id: u64, looping: bool) {
        #[cfg(feature = "audio-decode")]
        {
            if let Ok(mut guard) = self.entries.lock() {
                if let Some(entry) = guard.iter_mut().find(|e| e.voice_id == voice_id) {
                    entry.looping = looping;
                }
            }
            #[cfg(not(target_family = "wasm"))]
            self.wake.notify_one();
        }
        #[cfg(not(feature = "audio-decode"))]
        {
            let _ = (voice_id, looping);
        }
    }

    pub(crate) fn seek_ms(&self, voice_id: u64, position_ms: u32, new_ring: Arc<PcmRingBuffer>) {
        #[cfg(feature = "audio-decode")]
        {
            if let Ok(mut guard) = self.entries.lock() {
                if let Some(entry) = guard.iter_mut().find(|e| e.voice_id == voice_id) {
                    entry.seek_ms(position_ms, new_ring);
                }
            }
            #[cfg(not(target_family = "wasm"))]
            self.wake.notify_one();
        }
        #[cfg(not(feature = "audio-decode"))]
        {
            let _ = (voice_id, position_ms, new_ring);
        }
    }

    pub(crate) fn remove(&self, voice_id: u64) {
        #[cfg(feature = "audio-decode")]
        {
            if let Ok(mut guard) = self.entries.lock() {
                guard.retain(|e| e.voice_id != voice_id);
            }
        }
        #[cfg(not(feature = "audio-decode"))]
        {
            let _ = voice_id;
        }
    }

    #[cfg(any(test, target_os = "emscripten"))]
    pub(crate) fn pump_all(&self) {
        #[cfg(feature = "audio-decode")]
        {
            if let Ok(mut guard) = self.entries.lock() {
                for entry in guard.iter_mut() {
                    entry.refill();
                }
            }
        }
    }
}
