use std::rc::Rc;

use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::android::media::media_codec::{buffer_info_field, fill_output_buffer};
use crate::framework::android::os::message_pool;
use crate::framework::android::view::surface_view::SurfaceTarget;
use crate::framework::android::view::video_layer::VideoLayer;
use crate::framework::helpers::map_identity_key;
use crate::framework::state::{
    CodecCallback, MediaCodecEntry, MediaCodecQueuedOutput, MediaCodecState,
};
use crate::framework::vm::FrameworkVm;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec};
use crate::media::VideoOutput;

const CODEC: &str = "Landroid/media/MediaCodec;";
const EVENT_HANDLER: &str = "Landroid/media/MediaCodec$EventHandler;";
const BUFFER_INFO: &str = "Landroid/media/MediaCodec$BufferInfo;";
const CODEC_EXCEPTION: &str = "Landroid/media/MediaCodec$CodecException;";
const FORMAT: &str = "Landroid/media/MediaFormat;";
const MESSAGE: &str = "Landroid/os/Message;";

const EVENT_CALLBACK: i32 = 1;
const CB_INPUT_AVAILABLE: i32 = 1;
const CB_OUTPUT_AVAILABLE: i32 = 2;
const CB_ERROR: i32 = 3;
const CB_OUTPUT_FORMAT_CHANGE: i32 = 4;
const BUFFER_FLAG_END_OF_STREAM: i32 = 4;

// cite: frameworks-base MediaCodec.java#EventHandler, handleMessage, handleCallback, postEventFromNative
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: EVENT_HANDLER,
    superclass: Some("Landroid/os/Handler;"),
    interfaces: &[],
    modifiers: 0,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[MethodSpec {
        name: "handleMessage",
        proto: "(Landroid/os/Message;)V",
        handler: handle_event,
    }],
}];

pub(super) fn field(class: &str, name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: class.to_owned(),
        name: name.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
    }
}

pub(super) fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

// cite: frameworks-base MediaCodec.java#setCallback, getEventHandlerOn
pub(crate) fn set_callback(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([codec, callback, handler]) = call.args() else {
        return Ok(None);
    };
    let vm = call.vm();
    let codec_key = map_identity_key(codec);
    let previous = vm
        .framework()
        .audio
        .borrow_mut()
        .media_codecs
        .get_mut(&codec_key)
        .and_then(|entry| entry.callback.take());
    if let Some(previous) = previous {
        vm.remove_handler_runnables(&map_identity_key(&previous.handler), None);
    }
    if is_null(callback) {
        return Ok(Some(DexExecutionResult::Void));
    }
    if is_null(handler) {
        return Ok(None);
    }
    let event_handler = vm.allocate_object(EVENT_HANDLER.to_owned());
    vm.write_stored_instance_field(
        &event_handler,
        &field(EVENT_HANDLER, "mCodec", CODEC),
        codec.clone(),
    );
    if let Some(looper) = vm.vm_handler_looper(&map_identity_key(handler)) {
        vm.set_handler_looper(map_identity_key(&event_handler), looper);
    }
    let mut audio = vm.framework().audio.borrow_mut();
    let Some(entry) = audio.media_codecs.get_mut(&codec_key) else {
        drop(audio);
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    };
    entry.callback = Some(CodecCallback {
        handler: event_handler,
        callback: callback.clone(),
    });
    Ok(Some(DexExecutionResult::Void))
}

enum CodecEvent {
    Input(usize),
    Format(Option<(u32, u32)>),
    Output(usize, MediaCodecQueuedOutput),
    Error(String),
}

fn take_video_progress(
    entry: &mut MediaCodecEntry,
    frames_on_surface: usize,
) -> Option<CodecEvent> {
    let worker = entry.video.as_ref()?.worker.as_ref()?;
    if let Some(error) = worker.take_error() {
        entry.state = MediaCodecState::Error;
        return Some(CodecEvent::Error(error.to_string()));
    }
    entry.free_input_slots.extend(worker.take_consumed_slots());
    // cite: frameworks-base MediaCodec.java#releaseOutputBuffer
    while entry.queued_outputs.len() + frames_on_surface < entry.free_output_slots.len() {
        let output = match worker.take_output() {
            Some(VideoOutput::Frame(frame)) => {
                entry.last_pts_us = frame.pts_us();
                MediaCodecQueuedOutput {
                    bytes: Vec::new(),
                    presentation_time_us: frame.pts_us(),
                    flags: 0,
                    frame: Some(frame),
                }
            }
            Some(VideoOutput::EndOfStream) => MediaCodecQueuedOutput {
                bytes: Vec::new(),
                presentation_time_us: entry.last_pts_us,
                flags: BUFFER_FLAG_END_OF_STREAM,
                frame: None,
            },
            None => break,
        };
        entry.queued_outputs.push_back(output);
    }
    None
}

fn take_events(entry: &mut MediaCodecEntry, frames_on_surface: usize) -> Vec<CodecEvent> {
    if let Some(error) = take_video_progress(entry, frames_on_surface) {
        return vec![error];
    }
    let mut events = Vec::new();
    while let (Some(output), Some(&slot)) = (
        entry.queued_outputs.front(),
        entry.free_output_slots.front(),
    ) {
        let size = output
            .frame
            .as_ref()
            .map(|frame| (frame.width(), frame.height()));
        let known_size = entry.video.as_ref().and_then(|video| video.output_size);
        if !entry.output_format_emitted || (size.is_some() && size != known_size) {
            entry.output_format_emitted = true;
            events.push(CodecEvent::Format(size));
            if let Some(video) = entry.video.as_mut() {
                video.output_size = size;
            }
        }
        entry.free_output_slots.pop_front();
        entry.dequeued_output_slots.insert(slot);
        events.extend(
            entry
                .queued_outputs
                .pop_front()
                .map(|output| CodecEvent::Output(slot, output)),
        );
    }
    if !entry.input_eos && entry.queued_outputs.len() < entry.output_buffers.len() {
        while let Some(slot) = entry.free_input_slots.pop_front() {
            entry.dequeued_input_slots.insert(slot);
            events.push(CodecEvent::Input(slot));
        }
    }
    events
}

pub(crate) fn deliver_codec_events(vm: &dyn FrameworkVm, codec_key: &str) -> usize {
    let (callback, events) = {
        let mut audio = vm.framework().audio.borrow_mut();
        let Some(entry) = audio.media_codecs.get_mut(codec_key) else {
            return 0;
        };
        let Some(callback) = entry.callback.clone() else {
            return 0;
        };
        if entry.state != MediaCodecState::Executing {
            return 0;
        }
        let frames_on_surface = match entry.video.as_ref().map(|video| &video.target) {
            Some(SurfaceTarget::View(view_key)) => vm
                .framework()
                .gles
                .borrow()
                .video_layers
                .get(view_key)
                .map_or(0, VideoLayer::waiting_frame_count),
            _ => 0,
        };
        (callback, take_events(entry, frames_on_surface))
    };
    let count = events.len();
    for event in events {
        post_event(vm, codec_key, &callback, event);
    }
    count
}

pub(crate) fn pump_media_codecs(vm: &dyn FrameworkVm) -> usize {
    let waiting: Vec<String> = vm
        .framework()
        .audio
        .borrow()
        .media_codecs
        .iter()
        .filter(|(_, entry)| entry.awaits_video_worker())
        .map(|(key, _)| key.clone())
        .collect();
    waiting
        .iter()
        .map(|codec_key| deliver_codec_events(vm, codec_key))
        .sum()
}

// cite: frameworks-base MediaCodec.java#postEventFromNative, CB_INPUT_AVAILABLE, CB_OUTPUT_AVAILABLE, CB_ERROR, CB_OUTPUT_FORMAT_CHANGE
fn post_event(vm: &dyn FrameworkVm, codec_key: &str, callback: &CodecCallback, event: CodecEvent) {
    let (kind, index, object) = match event {
        CodecEvent::Input(slot) => (CB_INPUT_AVAILABLE, slot as i32, DexValue::Null),
        CodecEvent::Format(size) => (
            CB_OUTPUT_FORMAT_CHANGE,
            0,
            changed_output_format(vm, codec_key, size),
        ),
        CodecEvent::Output(slot, output) => (
            CB_OUTPUT_AVAILABLE,
            slot as i32,
            output_buffer_info(vm, codec_key, slot, output),
        ),
        CodecEvent::Error(message) => (CB_ERROR, 0, codec_exception(vm, &message)),
    };
    let message = message_pool::obtain(vm);
    for (name, type_descriptor, value) in [
        ("what", "I", DexValue::Int(EVENT_CALLBACK)),
        ("arg1", "I", DexValue::Int(kind)),
        ("arg2", "I", DexValue::Int(index)),
        ("obj", "Ljava/lang/Object;", object),
        ("target", "Landroid/os/Handler;", callback.handler.clone()),
    ] {
        vm.write_stored_instance_field(&message, &field(MESSAGE, name, type_descriptor), value);
    }
    vm.vm_post_handler_runnable(map_identity_key(&callback.handler), message, 0, false);
}

fn codec_exception(vm: &dyn FrameworkVm, message: &str) -> DexValue {
    let exception = vm.allocate_object(CODEC_EXCEPTION.to_owned());
    vm.write_stored_instance_field(
        &exception,
        &field(
            "Ljava/lang/Throwable;",
            "detailMessage",
            "Ljava/lang/String;",
        ),
        DexValue::String(Rc::from(message)),
    );
    exception
}

// cite: frameworks-base MediaFormat.java#KEY_MIME, KEY_WIDTH, KEY_HEIGHT, MIMETYPE_VIDEO_RAW
fn changed_output_format(
    vm: &dyn FrameworkVm,
    codec_key: &str,
    size: Option<(u32, u32)>,
) -> DexValue {
    let mut audio = vm.framework().audio.borrow_mut();
    let Some(entry) = audio.media_codecs.get_mut(codec_key) else {
        return DexValue::Null;
    };
    let Some((width, height)) = size else {
        return entry.output_format.clone().unwrap_or(DexValue::Null);
    };
    let configured_key = entry.format.as_ref().map(map_identity_key);
    let format = vm.allocate_object(FORMAT.to_owned());
    entry.output_format = Some(format.clone());
    let mut values = configured_key
        .and_then(|key| audio.media_formats.get(&key).cloned())
        .unwrap_or_default();
    values.insert("mime".to_owned(), DexValue::String(Rc::from("video/raw")));
    values.insert("width".to_owned(), DexValue::Int(width as i32));
    values.insert("height".to_owned(), DexValue::Int(height as i32));
    audio
        .media_formats
        .insert(map_identity_key(&format), values);
    format
}

fn output_buffer_info(
    vm: &dyn FrameworkVm,
    codec_key: &str,
    slot: usize,
    output: MediaCodecQueuedOutput,
) -> DexValue {
    let size = match output.frame {
        Some(frame) => {
            let size = (frame.width() * frame.height() * 3 / 2) as i32;
            if let Some(video) = vm
                .framework()
                .audio
                .borrow_mut()
                .media_codecs
                .get_mut(codec_key)
                .and_then(|entry| entry.video.as_mut())
            {
                video.held_frames.insert(slot, frame);
            }
            size
        }
        None => {
            let buffer = vm
                .framework()
                .audio
                .borrow()
                .media_codecs
                .get(codec_key)
                .and_then(|entry| entry.output_buffers.get(slot).cloned());
            buffer.map_or(0, |buffer| fill_output_buffer(vm, &buffer, &output.bytes))
        }
    };
    let info = vm.allocate_object(BUFFER_INFO.to_owned());
    for (name, type_descriptor, value) in [
        ("offset", "I", DexValue::Int(0)),
        ("size", "I", DexValue::Int(size)),
        (
            "presentationTimeUs",
            "J",
            DexValue::Long(output.presentation_time_us),
        ),
        ("flags", "I", DexValue::Int(output.flags)),
    ] {
        vm.write_stored_instance_field(&info, &buffer_info_field(name, type_descriptor), value);
    }
    info
}

fn handle_event(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([handler, message]) = call.args() else {
        return Ok(None);
    };
    let read = |name: &str, type_descriptor: &str| {
        call.read_field(message, &field(MESSAGE, name, type_descriptor))
            .unwrap_or(DexValue::Null)
    };
    let Some(codec) = call.read_field(handler, &field(EVENT_HANDLER, "mCodec", CODEC)) else {
        return Ok(None);
    };
    let callback = call
        .audio()
        .media_codecs
        .get(&call.value_identity_key(&codec))
        .and_then(|entry| entry.callback.as_ref())
        .map(|callback| callback.callback.clone());
    let Some(callback) = callback else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let index = read("arg2", "I");
    let object = read("obj", "Ljava/lang/Object;");
    let (name, parameters, arguments): (_, &[&str], _) = match read("arg1", "I") {
        DexValue::Int(CB_INPUT_AVAILABLE) => {
            ("onInputBufferAvailable", &[CODEC, "I"], vec![codec, index])
        }
        DexValue::Int(CB_OUTPUT_AVAILABLE) => (
            "onOutputBufferAvailable",
            &[CODEC, "I", BUFFER_INFO],
            vec![codec, index, object],
        ),
        DexValue::Int(CB_ERROR) => ("onError", &[CODEC, CODEC_EXCEPTION], vec![codec, object]),
        DexValue::Int(CB_OUTPUT_FORMAT_CHANGE) => (
            "onOutputFormatChanged",
            &[CODEC, FORMAT],
            vec![codec, object],
        ),
        _ => return Ok(None),
    };
    let proto = DexProto {
        shorty: std::iter::once('V')
            .chain(
                parameters
                    .iter()
                    .map(|parameter| if *parameter == "I" { 'I' } else { 'L' }),
            )
            .collect(),
        return_type: "V".to_owned(),
        parameters: parameters.iter().map(|name| (*name).to_owned()).collect(),
    };
    call.vm()
        .dispatch_object_method(&callback, name, proto, arguments, name, call.depth())
        .map(Some)
}
