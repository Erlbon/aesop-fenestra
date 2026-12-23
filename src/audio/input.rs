use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(all(feature = "audio", not(target_family = "wasm")))]
use std::thread::JoinHandle;
#[cfg(not(target_family = "wasm"))]
use std::time::{Duration, Instant};

use super::output::AudioBackendKind;
use super::ring::PcmRingBuffer;

const MIN_CAPTURE_WAIT_NANOS: i64 = 2_000_000;
const MAX_CAPTURE_WAIT_NANOS: i64 = 30_000_000;
const RESAMPLER_SCRATCH_CAPACITY: usize = 16_384;
const SILENT_PUMP_CHUNK_SAMPLES: usize = 4_096;

pub(crate) struct CaptureResampler {
    source_rate: u32,
    source_channels: usize,
    target_rate: u32,
    target_channels: usize,
    phase_num: u64,
    pending_frame: Option<[f32; 2]>,
    lp_state: [f32; 2],
    lp_alpha: f32,
    scratch: Vec<f32>,
    convert_scratch: Vec<f32>,
}

impl CaptureResampler {
    pub(crate) fn new(
        source_rate: u32,
        source_channels: u16,
        target_rate: u32,
        target_channels: u16,
    ) -> Self {
        let src = source_rate.max(4_000);
        let dst = target_rate.max(4_000);
        let lp_alpha = if src > dst {
            let ratio = (dst as f32) / (src as f32);
            (ratio * std::f32::consts::PI * 0.45).clamp(0.05, 1.0)
        } else {
            1.0
        };
        Self {
            source_rate: src,
            source_channels: usize::from(source_channels.max(1)),
            target_rate: dst,
            target_channels: usize::from(target_channels.clamp(1, 2)),
            phase_num: 0,
            pending_frame: None,
            lp_state: [0.0; 2],
            lp_alpha,
            scratch: Vec::with_capacity(RESAMPLER_SCRATCH_CAPACITY),
            convert_scratch: Vec::with_capacity(RESAMPLER_SCRATCH_CAPACITY),
        }
    }

    fn map_frame_channels(
        frame: &[f32],
        source_channels: usize,
        target_channels: usize,
    ) -> [f32; 2] {
        if target_channels == 1 {
            let sum: f32 = frame.iter().copied().sum();
            let mono = (sum / (source_channels as f32)).clamp(-1.0, 1.0);
            [mono, mono]
        } else if source_channels == 1 {
            let mono = frame[0].clamp(-1.0, 1.0);
            [mono, mono]
        } else {
            [frame[0].clamp(-1.0, 1.0), frame[1].clamp(-1.0, 1.0)]
        }
    }

    #[inline]
    fn flush_scratch(&mut self, ring: &PcmRingBuffer) -> usize {
        if self.scratch.is_empty() {
            return 0;
        }
        let written = ring.push_f32(&self.scratch);
        self.scratch.clear();
        written
    }

    #[inline]
    fn emit_sample_frame(&mut self, frame: [f32; 2], ring: &PcmRingBuffer) -> usize {
        let mut pushed = 0;
        if self.scratch.len() + self.target_channels > self.scratch.capacity() {
            pushed += self.flush_scratch(ring);
        }
        if self.target_channels == 1 {
            self.scratch.push(frame[0]);
        } else {
            self.scratch.push(frame[0]);
            self.scratch.push(frame[1]);
        }
        pushed
    }

    pub(crate) fn push_interleaved_f32(&mut self, input: &[f32], ring: &PcmRingBuffer) -> usize {
        let source_channels = self.source_channels;
        let target_channels = self.target_channels;
        let in_frames = input.len() / source_channels;
        if in_frames == 0 {
            return 0;
        }
        self.scratch.clear();
        let mut total_pushed = 0;
        if self.source_rate == self.target_rate {
            for idx in 0..in_frames {
                let start = idx * source_channels;
                let mapped = Self::map_frame_channels(
                    &input[start..start + source_channels],
                    source_channels,
                    target_channels,
                );
                total_pushed += self.emit_sample_frame(mapped, ring);
            }
            total_pushed += self.flush_scratch(ring);
            return total_pushed;
        }

        let step_num = u64::from(self.source_rate);
        let denom = u64::from(self.target_rate);
        let alpha = self.lp_alpha;
        let mut lp = self.lp_state;
        let had_pending = self.pending_frame.is_some();
        let pending = self.pending_frame.unwrap_or([0.0; 2]);
        let offset = usize::from(had_pending);
        let total_frames = in_frames + offset;

        if alpha < 1.0 {
            self.convert_scratch.clear();
            let needed = total_frames * 2;
            if self.convert_scratch.capacity() < needed {
                self.convert_scratch
                    .reserve(needed - self.convert_scratch.len());
            }
            if had_pending {
                self.convert_scratch.push(pending[0]);
                self.convert_scratch.push(pending[1]);
            }
            for idx in 0..in_frames {
                let start = idx * source_channels;
                let mapped = Self::map_frame_channels(
                    &input[start..start + source_channels],
                    source_channels,
                    target_channels,
                );
                if !had_pending && idx == 0 {
                    lp = mapped;
                } else {
                    lp[0] += alpha * (mapped[0] - lp[0]);
                    lp[1] += alpha * (mapped[1] - lp[1]);
                }
                self.convert_scratch.push(lp[0]);
                self.convert_scratch.push(lp[1]);
            }
            self.lp_state = lp;
            let limit = ((total_frames - 1) as u64).saturating_mul(denom);
            while self.phase_num < limit {
                let base = (self.phase_num / denom) as usize;
                let frac = ((self.phase_num % denom) as f32) / (denom as f32);
                let a0 = self.convert_scratch[base * 2];
                let a1 = self.convert_scratch[base * 2 + 1];
                let b0 = self.convert_scratch[(base + 1) * 2];
                let b1 = self.convert_scratch[(base + 1) * 2 + 1];
                total_pushed +=
                    self.emit_sample_frame([a0 + (b0 - a0) * frac, a1 + (b1 - a1) * frac], ring);
                self.phase_num = self.phase_num.saturating_add(step_num);
            }
            self.phase_num = self.phase_num.saturating_sub(limit);
            let last_idx = (total_frames - 1) * 2;
            self.pending_frame = Some([
                self.convert_scratch[last_idx],
                self.convert_scratch[last_idx + 1],
            ]);
            total_pushed += self.flush_scratch(ring);
            return total_pushed;
        }

        let frame_at = |index: usize| -> [f32; 2] {
            if had_pending && index == 0 {
                pending
            } else {
                let idx = (index - offset).min(in_frames - 1);
                let start = idx * source_channels;
                Self::map_frame_channels(
                    &input[start..start + source_channels],
                    source_channels,
                    target_channels,
                )
            }
        };

        let limit = ((total_frames - 1) as u64).saturating_mul(denom);
        while self.phase_num < limit {
            let base = (self.phase_num / denom) as usize;
            let frac = ((self.phase_num % denom) as f32) / (denom as f32);
            let a = frame_at(base);
            let b = frame_at(base + 1);
            total_pushed += self.emit_sample_frame(
                [a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac],
                ring,
            );
            self.phase_num = self.phase_num.saturating_add(step_num);
        }
        self.phase_num = self.phase_num.saturating_sub(limit);
        self.pending_frame = Some(frame_at(total_frames - 1));
        total_pushed += self.flush_scratch(ring);
        total_pushed
    }

    pub(crate) fn push_converted<T: Copy, F: Fn(T) -> f32>(
        &mut self,
        input: &[T],
        convert: F,
        ring: &PcmRingBuffer,
    ) -> usize {
        let ch = self.source_channels;
        let max_chunk_samples = ((RESAMPLER_SCRATCH_CAPACITY / 2) / ch).max(1) * ch;
        let mut total = 0;
        for chunk in input.chunks(max_chunk_samples) {
            let mut converted = std::mem::take(&mut self.convert_scratch);
            converted.clear();
            converted.extend(chunk.iter().copied().map(&convert));
            total += self.push_interleaved_f32(&converted, ring);
            self.convert_scratch = converted;
        }
        total
    }
}

struct SilentClock {
    #[cfg(not(target_family = "wasm"))]
    started_at: Instant,
    generated_frames: AtomicU64,
    manual_only: bool,
    zero_chunk: Box<[f32]>,
}

impl SilentClock {
    fn wall_clock() -> Self {
        Self {
            #[cfg(not(target_family = "wasm"))]
            started_at: Instant::now(),
            generated_frames: AtomicU64::new(0),
            manual_only: false,
            zero_chunk: vec![0.0f32; SILENT_PUMP_CHUNK_SAMPLES].into_boxed_slice(),
        }
    }

    #[cfg(test)]
    fn manual() -> Self {
        Self {
            #[cfg(not(target_family = "wasm"))]
            started_at: Instant::now(),
            generated_frames: AtomicU64::new(0),
            manual_only: true,
            zero_chunk: vec![0.0f32; SILENT_PUMP_CHUNK_SAMPLES].into_boxed_slice(),
        }
    }

    fn pump(&self, ring: &PcmRingBuffer, sample_rate: u32, channels: u16) {
        if self.manual_only {
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        let target_frames =
            (self.started_at.elapsed().as_secs_f64() * f64::from(sample_rate)) as u64;
        #[cfg(target_family = "wasm")]
        let target_frames = 0u64;
        let generated = self.generated_frames.load(Ordering::Acquire);
        if target_frames <= generated {
            return;
        }
        let ch = usize::from(channels).max(1);
        let max_ring_frames = ring.available_write() / ch;
        let mut remaining_frames = ((target_frames - generated) as usize).min(max_ring_frames);
        let mut pushed_frames = 0usize;
        let chunk_frames = self.zero_chunk.len() / ch;
        while remaining_frames > 0 {
            let n_frames = remaining_frames.min(chunk_frames);
            let written_samples = ring.push_f32(&self.zero_chunk[..n_frames * ch]);
            let written_frames = written_samples / ch;
            if written_frames == 0 {
                break;
            }
            pushed_frames += written_frames;
            remaining_frames -= written_frames;
        }
        if pushed_frames > 0 {
            self.generated_frames.store(
                generated.saturating_add(pushed_frames as u64),
                Ordering::Release,
            );
        }
    }
}

pub(crate) struct AudioCaptureStream {
    sample_rate: u32,
    channels: u16,
    ring: Arc<PcmRingBuffer>,
    stopped: Arc<AtomicBool>,
    live_mic: Arc<AtomicBool>,
    stream_dead: Arc<AtomicBool>,
    silent_clock: SilentClock,
    #[cfg(all(feature = "audio", not(target_family = "wasm")))]
    worker_handle: Mutex<Option<JoinHandle<()>>>,
    #[cfg(not(all(feature = "audio", not(target_family = "wasm"))))]
    _unused: Mutex<()>,
}

impl AudioCaptureStream {
    pub(crate) fn start(sample_rate: u32, channels: u16) -> Self {
        let rate = sample_rate.clamp(4_000, 192_000);
        let ch = channels.clamp(1, 2);
        let min_frames = (rate as usize).saturating_mul(2).max(4096);
        let ring = Arc::new(PcmRingBuffer::new(rate, ch, min_frames));
        let stopped = Arc::new(AtomicBool::new(false));
        let live_mic = Arc::new(AtomicBool::new(false));
        let stream_dead = Arc::new(AtomicBool::new(false));

        let backend = AudioBackendKind::from_env();
        if backend == AudioBackendKind::Null {
            return Self::build_silent(rate, ch, ring, stopped, live_mic);
        }

        #[cfg(all(feature = "audio", not(target_family = "wasm")))]
        {
            if let Some(handle) = spawn_cpal_input_thread(
                rate,
                ch,
                Arc::clone(&ring),
                Arc::clone(&stopped),
                Arc::clone(&live_mic),
                Arc::clone(&stream_dead),
            ) {
                return Self {
                    sample_rate: rate,
                    channels: ch,
                    ring,
                    stopped,
                    live_mic,
                    stream_dead,
                    silent_clock: SilentClock::wall_clock(),
                    worker_handle: Mutex::new(Some(handle)),
                };
            }
        }

        Self::build_silent(rate, ch, ring, stopped, live_mic)
    }

    fn build_silent(
        sample_rate: u32,
        channels: u16,
        ring: Arc<PcmRingBuffer>,
        stopped: Arc<AtomicBool>,
        live_mic: Arc<AtomicBool>,
    ) -> Self {
        Self {
            sample_rate,
            channels,
            ring,
            stopped,
            live_mic,
            stream_dead: Arc::new(AtomicBool::new(false)),
            silent_clock: SilentClock::wall_clock(),
            #[cfg(all(feature = "audio", not(target_family = "wasm")))]
            worker_handle: Mutex::new(None),
            #[cfg(not(all(feature = "audio", not(target_family = "wasm"))))]
            _unused: Mutex::new(()),
        }
    }

    #[cfg(test)]
    pub(crate) fn new_manual(sample_rate: u32, channels: u16) -> Self {
        let rate = sample_rate.clamp(4_000, 192_000);
        let ch = channels.clamp(1, 2);
        let ring = Arc::new(PcmRingBuffer::new(rate, ch, (rate as usize).max(4096)));
        Self {
            sample_rate: rate,
            channels: ch,
            ring,
            stopped: Arc::new(AtomicBool::new(false)),
            live_mic: Arc::new(AtomicBool::new(false)),
            stream_dead: Arc::new(AtomicBool::new(false)),
            silent_clock: SilentClock::manual(),
            #[cfg(all(feature = "audio", not(target_family = "wasm")))]
            worker_handle: Mutex::new(None),
            #[cfg(not(all(feature = "audio", not(target_family = "wasm"))))]
            _unused: Mutex::new(()),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn push_interleaved_f32(&self, samples: &[f32]) -> usize {
        self.ring.push_f32(samples)
    }

    #[allow(dead_code)]
    pub(crate) fn is_live_mic(&self) -> bool {
        self.live_mic.load(Ordering::Acquire)
    }

    pub(crate) fn is_dead(&self) -> bool {
        self.stream_dead.load(Ordering::Acquire)
    }

    pub(crate) fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub(crate) fn channels(&self) -> u16 {
        self.channels
    }

    pub(crate) fn available_frames(&self) -> usize {
        if !self.live_mic.load(Ordering::Acquire)
            && !self.stopped.load(Ordering::Acquire)
            && !self.stream_dead.load(Ordering::Acquire)
        {
            self.silent_clock
                .pump(&self.ring, self.sample_rate, self.channels);
        }
        self.ring.available_read_frames()
    }

    pub(crate) fn read_f32(&self, dst: &mut [f32]) -> usize {
        if !self.live_mic.load(Ordering::Acquire)
            && !self.stopped.load(Ordering::Acquire)
            && !self.stream_dead.load(Ordering::Acquire)
        {
            self.silent_clock
                .pump(&self.ring, self.sample_rate, self.channels);
        }
        self.ring.pop_f32(dst)
    }

    pub(crate) fn wait_nanos_for_frames(&self, needed_frames: usize) -> i64 {
        let avail = self.available_frames();
        let missing = needed_frames.saturating_sub(avail).max(1);
        let nanos = ((missing as u128) * 1_000_000_000u128) / u128::from(self.sample_rate.max(1));
        (nanos as i64).clamp(MIN_CAPTURE_WAIT_NANOS, MAX_CAPTURE_WAIT_NANOS)
    }

    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::Release);
        #[cfg(all(feature = "audio", not(target_family = "wasm")))]
        if let Ok(mut slot) = self.worker_handle.lock() {
            if let Some(handle) = slot.take() {
                handle.thread().unpark();
                let _ = handle.join();
            }
        }
    }
}

impl Drop for AudioCaptureStream {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(all(feature = "audio", not(target_family = "wasm")))]
fn spawn_cpal_input_thread(
    target_rate: u32,
    target_channels: u16,
    ring: Arc<PcmRingBuffer>,
    stopped: Arc<AtomicBool>,
    live_mic: Arc<AtomicBool>,
    stream_dead: Arc<AtomicBool>,
) -> Option<JoinHandle<()>> {
    use std::sync::mpsc;

    let (ready_tx, ready_rx) = mpsc::sync_channel::<bool>(1);
    let stopped_clone = Arc::clone(&stopped);
    let handle = std::thread::Builder::new()
        .name("aesopfenestra-audio-in".to_owned())
        .spawn(move || {
            use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

            let host = cpal::default_host();
            let Some(device) = host.default_input_device() else {
                crate::trace::event("audio", "cpal input: no default input device");
                let _ = ready_tx.send(false);
                return;
            };
            let Some((stream_config, sample_format, used_default)) =
                choose_input_config(&device, target_rate, target_channels)
            else {
                crate::trace::event("audio", "cpal input: no supported input config");
                let _ = ready_tx.send(false);
                return;
            };
            let worker_exit = Arc::new(AtomicBool::new(false));
            let make_err_fn = |exit_flag: Arc<AtomicBool>| {
                let err_live = Arc::clone(&live_mic);
                let err_dead = Arc::clone(&stream_dead);
                let err_thread = std::thread::current();
                move |err: cpal::StreamError| {
                    crate::trace::event("audio", format!("cpal input stream error: {err}"));
                    err_live.store(false, Ordering::Release);
                    err_dead.store(true, Ordering::Release);
                    exit_flag.store(true, Ordering::Release);
                    err_thread.unpark();
                }
            };

            let mut stream = build_cpal_input_stream(
                &device,
                &stream_config,
                sample_format,
                stream_config.sample_rate.0,
                stream_config.channels,
                target_rate,
                target_channels,
                Arc::clone(&ring),
                make_err_fn(Arc::clone(&worker_exit)),
            );
            if stream.is_none() && !used_default {
                if let Ok(default_cfg) = device.default_input_config() {
                    let default_format = default_cfg.sample_format();
                    let default_stream_cfg: cpal::StreamConfig = default_cfg.into();
                    stream = build_cpal_input_stream(
                        &device,
                        &default_stream_cfg,
                        default_format,
                        default_stream_cfg.sample_rate.0,
                        default_stream_cfg.channels,
                        target_rate,
                        target_channels,
                        Arc::clone(&ring),
                        make_err_fn(Arc::clone(&worker_exit)),
                    );
                }
            }
            let Some(stream) = stream else {
                crate::trace::event(
                    "audio",
                    format!("cpal input: failed to build stream for {sample_format:?}"),
                );
                let _ = ready_tx.send(false);
                return;
            };

            if let Err(err) = stream.play() {
                crate::trace::event("audio", format!("cpal input: stream.play failed ({err})"));
                drop(stream);
                let _ = ready_tx.send(false);
                return;
            }

            live_mic.store(true, Ordering::Release);
            let _ = ready_tx.send(true);
            while !stopped_clone.load(Ordering::Acquire) && !worker_exit.load(Ordering::Acquire) {
                std::thread::park();
            }
            live_mic.store(false, Ordering::Release);
            drop(stream);
        })
        .ok()?;

    match ready_rx.recv_timeout(Duration::from_millis(500)) {
        Ok(true) => Some(handle),
        _ => {
            stopped.store(true, Ordering::Release);
            handle.thread().unpark();
            let _ = handle.join();
            None
        }
    }
}

#[cfg(all(feature = "audio", not(target_family = "wasm")))]
fn sample_format_rank(fmt: cpal::SampleFormat) -> Option<u8> {
    match fmt {
        cpal::SampleFormat::F32 => Some(5),
        cpal::SampleFormat::I16 => Some(4),
        cpal::SampleFormat::I32 => Some(3),
        cpal::SampleFormat::U16 => Some(2),
        cpal::SampleFormat::U8 => Some(1),
        _ => None,
    }
}

#[cfg(all(feature = "audio", not(target_family = "wasm")))]
fn choose_input_config(
    device: &cpal::Device,
    target_rate: u32,
    target_channels: u16,
) -> Option<(cpal::StreamConfig, cpal::SampleFormat, bool)> {
    use cpal::traits::DeviceTrait;

    let mut best: Option<(u8, cpal::StreamConfig, cpal::SampleFormat)> = None;
    if let Ok(ranges) = device.supported_input_configs() {
        for range in ranges {
            if range.channels() == target_channels
                && range.min_sample_rate().0 <= target_rate
                && range.max_sample_rate().0 >= target_rate
            {
                let sample_format = range.sample_format();
                if let Some(rank) = sample_format_rank(sample_format) {
                    if best
                        .as_ref()
                        .is_none_or(|(best_rank, _, _)| rank > *best_rank)
                    {
                        let chosen = range.with_sample_rate(cpal::SampleRate(target_rate));
                        best = Some((rank, chosen.into(), sample_format));
                    }
                }
            }
        }
    }
    if let Some((_, cfg, fmt)) = best {
        return Some((cfg, fmt, false));
    }

    let default_cfg = device.default_input_config().ok()?;
    let sample_format = default_cfg.sample_format();
    Some((default_cfg.into(), sample_format, true))
}

#[cfg(all(feature = "audio", not(target_family = "wasm")))]
#[allow(clippy::too_many_arguments)]
fn build_cpal_input_stream<E>(
    device: &cpal::Device,
    stream_config: &cpal::StreamConfig,
    sample_format: cpal::SampleFormat,
    source_rate: u32,
    source_channels: u16,
    target_rate: u32,
    target_channels: u16,
    ring: Arc<PcmRingBuffer>,
    err_fn: E,
) -> Option<cpal::Stream>
where
    E: FnMut(cpal::StreamError) + Send + 'static,
{
    use cpal::traits::DeviceTrait;

    let mut resampler =
        CaptureResampler::new(source_rate, source_channels, target_rate, target_channels);
    match sample_format {
        cpal::SampleFormat::F32 => device
            .build_input_stream(
                stream_config,
                move |data: &[f32], _| {
                    resampler.push_interleaved_f32(data, &ring);
                },
                err_fn,
                None,
            )
            .ok(),
        cpal::SampleFormat::I16 => device
            .build_input_stream(
                stream_config,
                move |data: &[i16], _| {
                    resampler.push_converted(data, |s| f32::from(s) / 32768.0, &ring);
                },
                err_fn,
                None,
            )
            .ok(),
        cpal::SampleFormat::U16 => device
            .build_input_stream(
                stream_config,
                move |data: &[u16], _| {
                    resampler.push_converted(data, |s| (f32::from(s) / 32767.5) - 1.0, &ring);
                },
                err_fn,
                None,
            )
            .ok(),
        cpal::SampleFormat::I32 => device
            .build_input_stream(
                stream_config,
                move |data: &[i32], _| {
                    resampler.push_converted(data, |s| (s as f32) / 2_147_483_648.0, &ring);
                },
                err_fn,
                None,
            )
            .ok(),
        cpal::SampleFormat::U8 => device
            .build_input_stream(
                stream_config,
                move |data: &[u8], _| {
                    resampler.push_converted(data, |b| (f32::from(b) - 128.0) / 128.0, &ring);
                },
                err_fn,
                None,
            )
            .ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // cite: frameworks-base AudioRecord.java#AudioRecord, read
    #[test]
    fn capture_resampler_downsamples_48k_stereo_to_16k_mono() {
        let ring = PcmRingBuffer::new(16_000, 1, 4096);
        let mut resampler = CaptureResampler::new(48_000, 2, 16_000, 1);
        let mut input = Vec::with_capacity(480 * 2);
        for _ in 0..480 {
            input.push(0.6);
            input.push(0.2);
        }
        let pushed = resampler.push_interleaved_f32(&input, &ring);
        assert_eq!(pushed, 160);
        assert_eq!(ring.available_read_frames(), 160);
        let mut out = vec![0.0f32; 160];
        assert_eq!(ring.pop_f32(&mut out), 160);
        for sample in out {
            assert!((sample - 0.4).abs() < 1e-4, "expected 0.4, got {sample}");
        }
    }

    // cite: frameworks-base AudioRecord.java#AudioRecord, read
    #[test]
    fn capture_resampler_upsamples_16k_mono_to_48k_stereo() {
        let ring = PcmRingBuffer::new(48_000, 2, 4096);
        let mut resampler = CaptureResampler::new(16_000, 1, 48_000, 2);
        let input = vec![0.25f32; 160];
        let pushed = resampler.push_interleaved_f32(&input, &ring);
        assert_eq!(pushed, 477 * 2);
        let pushed_tail = resampler.push_interleaved_f32(&[0.25f32], &ring);
        assert_eq!(pushed_tail, 3 * 2);
        assert_eq!(ring.available_read_frames(), 480);
        let mut out = vec![0.0f32; 480 * 2];
        assert_eq!(ring.pop_f32(&mut out), 480 * 2);
        for sample in out {
            assert!((sample - 0.25).abs() < 1e-4, "expected 0.25, got {sample}");
        }
    }

    // cite: frameworks-base AudioRecord.java#AudioRecord, read
    #[test]
    fn capture_resampler_preserves_phase_continuity_across_chunks() {
        let ring_whole = PcmRingBuffer::new(16_000, 1, 4096);
        let mut resampler_whole = CaptureResampler::new(44_100, 1, 16_000, 1);
        let signal: Vec<f32> = (0..882).map(|i| ((i as f32) * 0.05).sin() * 0.8).collect();
        let n_whole = resampler_whole.push_interleaved_f32(&signal, &ring_whole);

        let ring_chunked = PcmRingBuffer::new(16_000, 1, 4096);
        let mut resampler_chunked = CaptureResampler::new(44_100, 1, 16_000, 1);
        let mut n_chunked = 0;
        for chunk in signal.chunks(147) {
            n_chunked += resampler_chunked.push_interleaved_f32(chunk, &ring_chunked);
        }
        assert_eq!(n_whole, n_chunked);
        let mut out_whole = vec![0.0f32; n_whole];
        let mut out_chunked = vec![0.0f32; n_chunked];
        assert_eq!(ring_whole.pop_f32(&mut out_whole), n_whole);
        assert_eq!(ring_chunked.pop_f32(&mut out_chunked), n_chunked);
        for (a, b) in out_whole.iter().zip(out_chunked.iter()) {
            assert!((a - b).abs() < 1e-5, "phase discontinuity: {a} vs {b}");
        }
    }

    // cite: frameworks-base AudioRecord.java#AudioRecord, read
    #[test]
    fn capture_resampler_converts_i16_and_u8_formats() {
        let ring = PcmRingBuffer::new(16_000, 1, 1024);
        let mut resampler = CaptureResampler::new(16_000, 1, 16_000, 1);
        let i16_in = [16_384i16, -16_384i16, 0i16];
        assert_eq!(
            resampler.push_converted(&i16_in, |s| f32::from(s) / 32768.0, &ring),
            3
        );
        let mut out = [0.0f32; 3];
        assert_eq!(ring.pop_f32(&mut out), 3);
        assert!((out[0] - 0.5).abs() < 1e-4);
        assert!((out[1] + 0.5).abs() < 1e-4);
        assert!(out[2].abs() < 1e-4);

        let u8_in = [255u8, 128u8, 0u8];
        assert_eq!(
            resampler.push_converted(&u8_in, |b| (f32::from(b) - 128.0) / 128.0, &ring),
            3
        );
        assert_eq!(ring.pop_f32(&mut out), 3);
        assert!((out[0] - (127.0 / 128.0)).abs() < 1e-4);
        assert!(out[1].abs() < 1e-4);
        assert!((out[2] + 1.0).abs() < 1e-4);
    }

    // cite: frameworks-base AudioRecord.java#read, READ_BLOCKING
    #[test]
    fn capture_stream_manual_push_pop_and_wait_nanos_clamping() {
        let stream = AudioCaptureStream::new_manual(16_000, 1);
        assert_eq!(stream.available_frames(), 0);
        assert_eq!(stream.wait_nanos_for_frames(1), MIN_CAPTURE_WAIT_NANOS);
        assert_eq!(stream.wait_nanos_for_frames(16_000), MAX_CAPTURE_WAIT_NANOS);
        assert_eq!(stream.wait_nanos_for_frames(160), 10_000_000);

        assert_eq!(stream.push_interleaved_f32(&[0.25, -0.25, 0.75, -0.75]), 4);
        assert_eq!(stream.available_frames(), 4);
        let mut dst = [0.0f32; 4];
        assert_eq!(stream.read_f32(&mut dst), 4);
        assert_eq!(dst, [0.25, -0.25, 0.75, -0.75]);
        assert_eq!(stream.available_frames(), 0);
        stream.stop();
    }

    // cite: frameworks-base AudioRecord.java#startRecording, read
    #[test]
    fn capture_stream_silent_clock_paces_by_wall_clock() {
        let rate = 16_000;
        let ring = Arc::new(PcmRingBuffer::new(rate, 1, 4096));
        let stream = AudioCaptureStream::build_silent(
            rate,
            1,
            ring,
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        std::thread::sleep(std::time::Duration::from_millis(25));
        let avail = stream.available_frames();
        assert!(
            avail >= 160,
            "expected wall-clock silent capture to produce >= 160 frames in 25ms, got {avail}"
        );
        let mut buf = vec![1.0f32; 160];
        assert_eq!(stream.read_f32(&mut buf), 160);
        assert!(buf.iter().all(|&s| s == 0.0));
        stream.stop();
    }
}
