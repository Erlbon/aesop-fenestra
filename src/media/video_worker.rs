use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use super::{DecodedVideoFrame, MediaError, VideoCodec, VideoDecoder};

const MAX_WAITING_FRAMES: usize = 4;

pub(crate) enum VideoOutput {
    Frame(DecodedVideoFrame),
    EndOfStream,
}

pub(crate) struct VideoInput {
    pub(crate) slot: usize,
    pub(crate) bytes: Vec<u8>,
    pub(crate) pts_us: i64,
    pub(crate) end_of_stream: bool,
    pub(crate) codec_config: bool,
}

#[derive(Default)]
struct WorkerState {
    inputs: VecDeque<VideoInput>,
    consumed_slots: Vec<usize>,
    outputs: VecDeque<VideoOutput>,
    error: Option<MediaError>,
    decoding: bool,
    generation: u64,
    flush_requested: bool,
    stop_requested: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<WorkerState>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, WorkerState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) struct VideoWorker {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl VideoWorker {
    pub(crate) fn start(codec: VideoCodec, csd: &[u8]) -> Result<Self, MediaError> {
        let decoder = VideoDecoder::new(codec, csd)?;
        let shared = Arc::new(Shared::default());
        let worker = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("video-decoder".to_owned())
            .spawn(move || run(decoder, &worker))
            .map_err(|error| MediaError::new(error.to_string()))?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    pub(crate) fn queue(&self, input: VideoInput) {
        self.shared.lock().inputs.push_back(input);
        self.shared.changed.notify_one();
    }

    pub(crate) fn take_consumed_slots(&self) -> Vec<usize> {
        std::mem::take(&mut self.shared.lock().consumed_slots)
    }

    pub(crate) fn take_output(&self) -> Option<VideoOutput> {
        let output = self.shared.lock().outputs.pop_front();
        self.shared.changed.notify_one();
        output
    }

    pub(crate) fn has_news(&self, output_wanted: bool) -> bool {
        let state = self.shared.lock();
        state.decoding
            || state.error.is_some()
            || !state.consumed_slots.is_empty()
            || (output_wanted && !state.outputs.is_empty())
            || (!state.inputs.is_empty() && state.outputs.len() < MAX_WAITING_FRAMES)
    }

    pub(crate) fn take_error(&self) -> Option<MediaError> {
        self.shared.lock().error.take()
    }

    pub(crate) fn flush(&self) {
        let mut state = self.shared.lock();
        state.inputs.clear();
        state.consumed_slots.clear();
        state.outputs.clear();
        state.error = None;
        state.generation += 1;
        state.flush_requested = true;
        self.shared.changed.notify_one();
    }
}

impl Drop for VideoWorker {
    fn drop(&mut self) {
        self.shared.lock().stop_requested = true;
        self.shared.changed.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

enum Work {
    Flush,
    Decode(VideoInput, u64),
}

fn next_work(shared: &Shared) -> Option<Work> {
    let mut state = shared
        .changed
        .wait_while(shared.lock(), |state| {
            let can_decode = !state.inputs.is_empty() && state.outputs.len() < MAX_WAITING_FRAMES;
            !state.stop_requested && !state.flush_requested && !can_decode
        })
        .unwrap_or_else(PoisonError::into_inner);
    if state.stop_requested {
        return None;
    }
    if std::mem::take(&mut state.flush_requested) {
        return Some(Work::Flush);
    }
    let input = state.inputs.pop_front()?;
    state.decoding = true;
    Some(Work::Decode(input, state.generation))
}

fn decode(decoder: &mut VideoDecoder, input: VideoInput) -> Result<Vec<VideoOutput>, MediaError> {
    let mut frames = Vec::new();
    if input.codec_config {
        decoder.decode_codec_config(input.bytes)?;
    } else if !input.bytes.is_empty() {
        frames = decoder.decode(input.bytes, input.pts_us)?;
    }
    if input.end_of_stream {
        frames.extend(decoder.finish()?);
    }
    let mut outputs: Vec<VideoOutput> = frames.into_iter().map(VideoOutput::Frame).collect();
    if input.end_of_stream {
        outputs.push(VideoOutput::EndOfStream);
    }
    Ok(outputs)
}

fn run(mut decoder: VideoDecoder, shared: &Shared) {
    while let Some(work) = next_work(shared) {
        match work {
            Work::Flush => decoder.flush(),
            Work::Decode(input, generation) => {
                let slot = input.slot;
                let result = decode(&mut decoder, input);
                let mut state = shared.lock();
                state.decoding = false;
                if state.generation != generation {
                    continue;
                }
                state.consumed_slots.push(slot);
                match result {
                    Ok(outputs) => state.outputs.extend(outputs),
                    Err(error) => state.error = Some(error),
                }
            }
        }
    }
}
