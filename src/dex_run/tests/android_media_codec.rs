use super::super::*;
use super::dex_builder::{build_dex, Op, TestClass, TestMethod};
use super::helpers::*;
use crate::framework::android::view::video_layer::show_due_video_frames;

const CODEC: &str = "Landroid/media/MediaCodec;";
const CALLBACK: &str = "Landroid/media/MediaCodec$Callback;";
const BUFFER_INFO: &str = "Landroid/media/MediaCodec$BufferInfo;";
const FORMAT: &str = "Landroid/media/MediaFormat;";
const HANDLER: &str = "Landroid/os/Handler;";
const HANDLER_THREAD: &str = "Landroid/os/HandlerThread;";
const HOLDER: &str = "Landroid/view/SurfaceHolder;";
const LOOPER: &str = "Landroid/os/Looper;";
const STRING: &str = "Ljava/lang/String;";
const SURFACE: &str = "Landroid/view/Surface;";
const SURFACE_VIEW: &str = "Landroid/view/SurfaceView;";
const RECORDER: &str = "Ltest/CodecRecorder;";
const BUFFER_FLAG_END_OF_STREAM: i32 = 4;

fn recorder_method(
    name: &'static str,
    parameters: &'static [&'static str],
    count: &'static str,
    keep: Option<Op>,
) -> TestMethod {
    let mut code = vec![Op::Sget(0, count), Op::AddLit8(0, 0, 1), Op::Sput(0, count)];
    code.extend(keep);
    code.push(Op::ReturnVoid);
    TestMethod {
        name,
        return_type: "V",
        parameters,
        constructor: false,
        registers: 2 + parameters.len() as u16,
        code,
    }
}

fn program() -> DexProgram {
    let bytes = build_dex(&TestClass {
        descriptor: RECORDER,
        superclass: "Ljava/lang/Object;",
        static_fields: &[
            ("inputs", "I"),
            ("outputs", "I"),
            ("formats", "I"),
            ("info", BUFFER_INFO),
            ("format", FORMAT),
        ],
        methods: vec![
            recorder_method("onInputBufferAvailable", &[CODEC, "I"], "inputs", None),
            recorder_method(
                "onOutputBufferAvailable",
                &[CODEC, "I", BUFFER_INFO],
                "outputs",
                Some(Op::SputObject(4, "info")),
            ),
            recorder_method(
                "onOutputFormatChanged",
                &[CODEC, FORMAT],
                "formats",
                Some(Op::SputObject(3, "format")),
            ),
        ],
    });
    DexProgram::new(vec![
        crate::dex::parse_dex_file("codec.dex", bytes).expect("dex")
    ])
}

fn invoke(
    program: &DexProgram,
    class: &str,
    name: &str,
    return_type: &str,
    parameters: &[&str],
    arguments: Vec<DexValue>,
) -> DexValue {
    let result = program.invoke_builtin_method(
        &test_method(class, name, return_type, parameters),
        Some(&test_invocation(arguments)),
    );
    match result {
        Some(DexExecutionResult::Void) => DexValue::Null,
        Some(DexExecutionResult::Int(value)) => DexValue::Int(value),
        Some(DexExecutionResult::Value(value)) => value,
        other => panic!("{class}.{name} gave {other:?}"),
    }
}

fn text(value: &str) -> DexValue {
    DexValue::String(std::rc::Rc::from(value))
}

fn recorded(program: &DexProgram, name: &str, type_descriptor: &str) -> DexValue {
    program
        .fw()
        .read_static_field(&DexFieldId {
            class_descriptor: RECORDER.to_owned(),
            type_descriptor: type_descriptor.to_owned(),
            name: name.to_owned(),
        })
        .unwrap_or(DexValue::Int(0))
}

fn run_until(program: &DexProgram, name: &str, expected: i32) {
    let started = std::time::Instant::now();
    while recorded(program, name, "I") != DexValue::Int(expected) {
        assert!(
            started.elapsed().as_secs() < 20,
            "{name} is {:?}, not {expected}",
            recorded(program, name, "I")
        );
        program.run_while_looper_waits(Some(1), 0).expect("wait");
    }
}

fn configured_codec(program: &DexProgram, view: &DexValue) -> DexValue {
    let thread = program.allocate_object(HANDLER_THREAD.to_owned());
    invoke(
        program,
        HANDLER_THREAD,
        "start",
        "V",
        &[],
        vec![thread.clone()],
    );
    let looper = invoke(
        program,
        HANDLER_THREAD,
        "getLooper",
        LOOPER,
        &[],
        vec![thread],
    );
    let handler = program.allocate_object(HANDLER.to_owned());
    invoke(
        program,
        HANDLER,
        "<init>",
        "V",
        &[LOOPER],
        vec![handler.clone(), looper],
    );
    let format = program.allocate_object(FORMAT.to_owned());
    invoke(program, FORMAT, "<init>", "V", &[], vec![format.clone()]);
    invoke(
        program,
        FORMAT,
        "setString",
        "V",
        &[STRING, STRING],
        vec![format.clone(), text("mime"), text("video/avc")],
    );
    for (name, value) in [("width", 66), ("height", 34)] {
        invoke(
            program,
            FORMAT,
            "setInteger",
            "V",
            &[STRING, "I"],
            vec![format.clone(), text(name), DexValue::Int(value)],
        );
    }
    let holder = invoke(
        program,
        SURFACE_VIEW,
        "getHolder",
        HOLDER,
        &[],
        vec![view.clone()],
    );
    let surface = invoke(program, HOLDER, "getSurface", SURFACE, &[], vec![holder]);
    let codec = invoke(
        program,
        CODEC,
        "createDecoderByType",
        CODEC,
        &[STRING],
        vec![text("video/avc")],
    );
    invoke(
        program,
        CODEC,
        "setCallback",
        "V",
        &[CALLBACK, HANDLER],
        vec![
            codec.clone(),
            program.allocate_object_descriptor(RECORDER),
            handler,
        ],
    );
    let texture_surface = program.allocate_object(SURFACE.to_owned());
    invoke(
        program,
        SURFACE,
        "<init>",
        "V",
        &["Landroid/graphics/SurfaceTexture;"],
        vec![
            texture_surface.clone(),
            program.allocate_object("Landroid/graphics/SurfaceTexture;".to_owned()),
        ],
    );
    invoke(
        program,
        CODEC,
        "configure",
        "V",
        &[FORMAT, SURFACE, "Landroid/media/MediaCrypto;", "I"],
        vec![
            codec.clone(),
            format,
            texture_surface,
            DexValue::Null,
            DexValue::Int(0),
        ],
    );
    invoke(
        program,
        CODEC,
        "setOutputSurface",
        "V",
        &[SURFACE],
        vec![codec.clone(), surface],
    );
    codec
}

fn queue(program: &DexProgram, codec: &DexValue, slot: i32, bytes: &[u8], flags: i32) {
    let buffer = invoke(
        program,
        CODEC,
        "getInputBuffer",
        "Ljava/nio/ByteBuffer;",
        &["I"],
        vec![codec.clone(), DexValue::Int(slot)],
    );
    program.runtime.framework.nio.borrow().buffers[&map_identity_key(&buffer)]
        .storage
        .borrow_mut()[..bytes.len()]
        .copy_from_slice(bytes);
    invoke(
        program,
        CODEC,
        "queueInputBuffer",
        "V",
        &["I", "I", "I", "J", "I"],
        vec![
            codec.clone(),
            DexValue::Int(slot),
            DexValue::Int(0),
            DexValue::Int(bytes.len() as i32),
            DexValue::Long(i64::from(slot) * 40_000),
            DexValue::Int(flags),
        ],
    );
}

fn release(program: &DexProgram, codec: &DexValue, slot: i32, how: (&str, DexValue)) {
    invoke(
        program,
        CODEC,
        "releaseOutputBuffer",
        "V",
        &["I", how.0],
        vec![codec.clone(), DexValue::Int(slot), how.1],
    );
}

fn shown_colour(program: &DexProgram, view: &DexValue) -> Option<[bool; 3]> {
    show_due_video_frames(program);
    let gles = program.runtime.framework.gles.borrow();
    let shown = gles
        .video_layers
        .get(&map_identity_key(view))?
        .shown
        .as_ref()?;
    let (width, height, rgba) = shown.rgba().unwrap();
    assert_eq!((width, height), (66, 34));
    Some([0, 1, 2].map(|channel| rgba[channel] > 127))
}

// cite: frameworks-base MediaCodec.java#setCallback, setOutputSurface, onInputBufferAvailable, onOutputBufferAvailable, onOutputFormatChanged, releaseOutputBuffer, flush, start
#[test]
fn video_codec_with_a_callback_shows_released_frames_on_its_surface_when_they_are_due() {
    if !crate::media::VideoCodec::Avc.is_available() {
        return;
    }
    const RED: Option<[bool; 3]> = Some([true, false, false]);
    const BLUE: Option<[bool; 3]> = Some([false, false, true]);
    let program = program();
    let view = program.allocate_object(SURFACE_VIEW.to_owned());
    program.fw().write_view_bounds(&view, 0, 0, 66, 34);
    let codec = configured_codec(&program, &view);
    invoke(&program, CODEC, "start", "V", &[], vec![codec.clone()]);
    run_until(&program, "inputs", 4);

    let access_units = crate::media::h264_test_access_units();
    for (slot, bytes) in access_units.iter().enumerate() {
        let flags = if slot == 3 {
            BUFFER_FLAG_END_OF_STREAM
        } else {
            0
        };
        queue(&program, &codec, slot as i32, bytes, flags);
    }
    run_until(&program, "outputs", 4);
    assert_eq!(recorded(&program, "formats", "I"), DexValue::Int(1));
    let format = recorded(&program, "format", FORMAT);
    let width = invoke(
        &program,
        FORMAT,
        "getInteger",
        "I",
        &[STRING],
        vec![format, text("width")],
    );
    assert_eq!(width, DexValue::Int(66));

    assert_eq!(shown_colour(&program, &view), None);
    release(&program, &codec, 0, ("Z", DexValue::Int(1)));
    assert_eq!(shown_colour(&program, &view), RED);
    release(&program, &codec, 1, ("Z", DexValue::Int(0)));
    let due = program.fw().current_monotonic_time_nanos() + 5_000_000;
    release(&program, &codec, 2, ("J", DexValue::Long(due)));
    assert_eq!(shown_colour(&program, &view), RED);
    program.runtime.vm.borrow_mut().main_thread_uptime_millis += 6;
    assert_eq!(shown_colour(&program, &view), BLUE);

    run_until(&program, "outputs", 5);
    let flags = program.read_stored_instance_field(
        &recorded(&program, "info", BUFFER_INFO),
        &DexFieldId {
            class_descriptor: BUFFER_INFO.to_owned(),
            type_descriptor: "I".to_owned(),
            name: "flags".to_owned(),
        },
    );
    assert_eq!(flags, Some(DexValue::Int(BUFFER_FLAG_END_OF_STREAM)));

    invoke(&program, CODEC, "flush", "V", &[], vec![codec.clone()]);
    program.run_while_looper_waits(Some(1), 0).expect("wait");
    assert_eq!(recorded(&program, "inputs", "I"), DexValue::Int(4));
    invoke(&program, CODEC, "start", "V", &[], vec![codec.clone()]);
    run_until(&program, "inputs", 8);
    queue(
        &program,
        &codec,
        0,
        access_units[0],
        BUFFER_FLAG_END_OF_STREAM,
    );
    run_until(&program, "outputs", 7);
    release(&program, &codec, 0, ("Z", DexValue::Int(1)));
    assert_eq!(shown_colour(&program, &view), RED);
}

// cite: frameworks-base MediaCodecInfo.java#getAudioCapabilities, applyLevelLimits, MAX_INPUT_CHANNEL_COUNT
#[test]
fn aosp_media_codec_info_reports_the_audio_limits_of_an_aac_decoder() {
    const CAPABILITIES: &str = "Landroid/media/MediaCodecInfo$CodecCapabilities;";
    const AUDIO: &str = "Landroid/media/MediaCodecInfo$AudioCapabilities;";
    let program = DexProgram::new(Vec::new());
    let capabilities_of = |codec: &str| {
        let capabilities = DexValue::Reference(format!("{CAPABILITIES}:{codec}").into());
        call(
            &program,
            &capabilities,
            "getAudioCapabilities",
            &[],
            AUDIO,
            &[],
        )
    };
    let aac = capabilities_of("c2.ffmpeg.aac.decoder");
    let supports = |rate: i32| {
        call(
            &program,
            &aac,
            "isSampleRateSupported",
            &["I"],
            "Z",
            &[DexValue::Int(rate)],
        )
    };

    assert_eq!(supports(44_100), DexValue::Int(1));
    assert_eq!(supports(44_101), DexValue::Int(0));
    assert_eq!(
        call(&program, &aac, "getMaxInputChannelCount", &[], "I", &[]),
        DexValue::Int(30)
    );
    assert_eq!(capabilities_of("c2.ffmpeg.avc.decoder"), DexValue::Null);
}

// cite: frameworks-base MediaCodec.java#setParameters, PARAMETER_KEY_REQUEST_SYNC_FRAME
// cite: frameworks-base MediaFormat.java#KEY_OPERATING_RATE
#[test]
fn media_codec_takes_the_operating_rate_hint_and_reports_unsupported_parameters() {
    const BUNDLE: &str = "Landroid/os/Bundle;";
    let program = DexProgram::new(Vec::new());
    let set_parameter = |key: &str, setter: &str, kind: &str, value: DexValue| {
        let bundle = construct(&program, BUNDLE, &[], &[]);
        let arguments = [string_value(key), value];
        call(&program, &bundle, setter, &[STRING, kind], "V", &arguments);
        call_library(
            &program,
            CODEC,
            "setParameters(Landroid/os/Bundle;)V",
            vec![DexValue::Reference(CODEC.into()), bundle],
        )
    };

    assert_eq!(
        set_parameter("operating-rate", "putFloat", "F", DexValue::Float(60.0)),
        Some(DexExecutionResult::Void)
    );
    assert_eq!(
        set_parameter("request-sync", "putInt", "I", DexValue::Int(0)),
        None
    );
}
