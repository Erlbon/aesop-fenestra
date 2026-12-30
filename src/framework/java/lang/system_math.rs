use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::process;
use crate::framework::java::lang::throwable::stack_trace_lines;
use crate::framework::java::lang::{
    primitives_impl as java_primitives, reflect_impl as reflection,
};
use crate::framework::java::text::impls as java_text;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, HandlerResult, MethodSpec,
    StaticFieldSpec, StaticFieldValue, ACC_FINAL, ACC_PUBLIC,
};

const PROPERTIES: &str = "Ljava/util/Properties;";

const BOOTSTRAP_PROPERTIES: &[&str] = &[
    "file.separator",
    "java.home",
    "java.io.tmpdir",
    "java.vm.name",
    "line.separator",
    "os.name",
    "path.separator",
    "user.dir",
    "user.home",
    "user.locale",
    "user.name",
];

const FIRST_APPLICATION_UID: i32 = 10_000;

pub(crate) const NATIVES: &[(&str, &[MethodSpec])] = &[
    // cite: libcore Math.java#sin, cos, tan, asin, acos, atan, exp, log, log10, sqrt, cbrt, IEEEremainder, ceil, floor, rint, atan2, pow, sinh, cosh, tanh, hypot, expm1, log1p
    (
        "Ljava/lang/Math;",
        methods![
            "sin" "(D)D" => |call| of_double(call, f64::sin),
            "cos" "(D)D" => |call| of_double(call, f64::cos),
            "tan" "(D)D" => |call| of_double(call, f64::tan),
            "asin" "(D)D" => |call| of_double(call, f64::asin),
            "acos" "(D)D" => |call| of_double(call, f64::acos),
            "atan" "(D)D" => |call| of_double(call, f64::atan),
            "exp" "(D)D" => |call| of_double(call, f64::exp),
            "log" "(D)D" => |call| of_double(call, f64::ln),
            "log10" "(D)D" => |call| of_double(call, f64::log10),
            "sqrt" "(D)D" => |call| of_double(call, f64::sqrt),
            "cbrt" "(D)D" => |call| of_double(call, f64::cbrt),
            "ceil" "(D)D" => |call| of_double(call, f64::ceil),
            "floor" "(D)D" => |call| of_double(call, f64::floor),
            "rint" "(D)D" => |call| of_double(call, f64::round_ties_even),
            "sinh" "(D)D" => |call| of_double(call, f64::sinh),
            "cosh" "(D)D" => |call| of_double(call, f64::cosh),
            "tanh" "(D)D" => |call| of_double(call, f64::tanh),
            "expm1" "(D)D" => |call| of_double(call, f64::exp_m1),
            "log1p" "(D)D" => |call| of_double(call, f64::ln_1p),
            "IEEEremainder" "(DD)D" => |call| of_two_doubles(call, java_primitives::ieee_remainder),
            "atan2" "(DD)D" => |call| of_two_doubles(call, f64::atan2),
            "pow" "(DD)D" => |call| of_two_doubles(call, f64::powf),
            "hypot" "(DD)D" => |call| of_two_doubles(call, f64::hypot),
        ],
    ),
    // cite: libcore StrictMath.java#log, sqrt, cbrt, IEEEremainder, sinh, cosh, tanh, expm1, log1p
    (
        "Ljava/lang/StrictMath;",
        methods![
            "log" "(D)D" => |call| of_double(call, java_primitives::strict_math_log),
            "sqrt" "(D)D" => |call| of_double(call, f64::sqrt),
            "cbrt" "(D)D" => |call| of_double(call, f64::cbrt),
            "IEEEremainder" "(DD)D" => |call| of_two_doubles(call, java_primitives::ieee_remainder),
            "sinh" "(D)D" => |call| of_double(call, f64::sinh),
            "cosh" "(D)D" => |call| of_double(call, f64::cosh),
            "tanh" "(D)D" => |call| of_double(call, f64::tanh),
            "expm1" "(D)D" => |call| of_double(call, f64::exp_m1),
            "log1p" "(D)D" => |call| of_double(call, f64::ln_1p),
        ],
    ),
];

fn of_double(call: &FrameworkCall<'_>, compute: fn(f64) -> f64) -> HandlerResult {
    let value = call
        .invocation()
        .and_then(java_primitives::single_double_argument);
    Ok(value.map(|value| double(compute(value))))
}

fn of_two_doubles(call: &FrameworkCall<'_>, compute: fn(f64, f64) -> f64) -> HandlerResult {
    let values = call
        .invocation()
        .and_then(java_primitives::double_pair_arguments);
    Ok(values.map(|(first, second)| double(compute(first, second))))
}

// cite: libcore System.java#System, out, err
// cite: libcore Runtime.java#Runtime
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/System;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "out",
                type_descriptor: "Ljava/io/PrintStream;",
                value: StaticFieldValue::Dynamic(system_out),
            },
            StaticFieldSpec {
                name: "err",
                type_descriptor: "Ljava/io/PrintStream;",
                value: StaticFieldValue::Dynamic(system_err),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: libcore System.java#getProperties, lineSeparator, logE, logW
            MethodSpec {
                name: "getProperties",
                proto: "()Ljava/util/Properties;",
                handler: system_get_properties,
            },
            MethodSpec {
                name: "lineSeparator",
                proto: "()Ljava/lang/String;",
                handler: system_line_separator,
            },
            MethodSpec {
                name: "logE",
                proto: "(Ljava/lang/String;)V",
                handler: system_log,
            },
            MethodSpec {
                name: "logI",
                proto: "(Ljava/lang/String;)V",
                handler: system_log,
            },
            MethodSpec {
                name: "logW",
                proto: "(Ljava/lang/String;)V",
                handler: system_log,
            },
            MethodSpec {
                name: "logW",
                proto: "(Ljava/lang/String;Ljava/lang/Throwable;)V",
                handler: system_log,
            },
            MethodSpec {
                name: "logI",
                proto: "(Ljava/lang/String;Ljava/lang/Throwable;)V",
                handler: system_log,
            },
            // cite: libcore System.java#getSecurityManager
            MethodSpec {
                name: "getSecurityManager",
                proto: "()Ljava/lang/SecurityManager;",
                handler: system_get_security_manager,
            },
            MethodSpec {
                name: "currentTimeMillis",
                proto: "()J",
                handler: system_current_time_millis,
            },
            MethodSpec {
                name: "nanoTime",
                proto: "()J",
                handler: system_nano_time,
            },
            MethodSpec {
                name: "getProperty",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: system_get_property,
            },
            MethodSpec {
                name: "getProperty",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                handler: system_get_property,
            },
            MethodSpec {
                name: "setProperty",
                proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                handler: system_set_property,
            },
            MethodSpec {
                name: "arraycopy",
                proto: "(Ljava/lang/Object;ILjava/lang/Object;II)V",
                handler: system_arraycopy,
            },
            MethodSpec {
                name: "identityHashCode",
                proto: "(Ljava/lang/Object;)I",
                handler: system_identity_hash_code,
            },
            // cite: libcore System.java#getenv
            MethodSpec {
                name: "getenv",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: process::get_variable,
            },
            MethodSpec {
                name: "getenv",
                proto: "()Ljava/util/Map;",
                handler: process::get_environment,
            },
            // cite: libcore System.java#loadLibrary, gc
            MethodSpec {
                name: "loadLibrary",
                proto: "(Ljava/lang/String;)V",
                handler: system_load_library,
            },
            MethodSpec {
                name: "gc",
                proto: "()V",
                handler: system_gc,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Runtime;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getRuntime",
                proto: "()Ljava/lang/Runtime;",
                handler: runtime_get_runtime,
            },
            // cite: libcore Runtime.java#exec
            MethodSpec {
                name: "exec",
                proto: "(Ljava/lang/String;)Ljava/lang/Process;",
                handler: process::exec,
            },
            MethodSpec {
                name: "exec",
                proto: "(Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/Process;",
                handler: process::exec,
            },
            MethodSpec {
                name: "exec",
                proto: "(Ljava/lang/String;[Ljava/lang/String;Ljava/io/File;)Ljava/lang/Process;",
                handler: process::exec,
            },
            MethodSpec {
                name: "exec",
                proto: "([Ljava/lang/String;)Ljava/lang/Process;",
                handler: process::exec,
            },
            MethodSpec {
                name: "exec",
                proto: "([Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/Process;",
                handler: process::exec,
            },
            MethodSpec {
                name: "exec",
                proto: "([Ljava/lang/String;[Ljava/lang/String;Ljava/io/File;)Ljava/lang/Process;",
                handler: process::exec,
            },
            // cite: libcore Runtime.java#addShutdownHook
            MethodSpec {
                name: "addShutdownHook",
                proto: "(Ljava/lang/Thread;)V",
                handler: system_gc,
            },
            MethodSpec {
                name: "availableProcessors",
                proto: "()I",
                handler: runtime_available_processors,
            },
            // cite: art java_lang_Runtime.cc#Runtime_maxMemory
            // cite: frameworks-base ActivityManager.java#getMemoryClass
            MethodSpec {
                name: "maxMemory",
                proto: "()J",
                handler: runtime_max_memory,
            },
            // cite: libcore Runtime.java#totalMemory, freeMemory
            // cite: art heap.cc#GetTotalMemory
            // cite: art heap.h#GetFreeMemory
            MethodSpec {
                name: "totalMemory",
                proto: "()J",
                handler: runtime_total_memory,
            },
            MethodSpec {
                name: "freeMemory",
                proto: "()J",
                handler: runtime_free_memory,
            },
        ],
    },
];

fn system_out(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/os/AndroidPrintStream;:System.out",
    )))
}

fn system_err(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Lcom/android/internal/os/AndroidPrintStream;:System.err",
    )))
}

fn system_get_security_manager(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn system_current_time_millis(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        call.vm().current_wall_clock_millis(),
    ))))
}

fn system_nano_time(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        call.vm().current_monotonic_time_nanos(),
    ))))
}

fn properties_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/System;".to_owned(),
        type_descriptor: PROPERTIES.to_owned(),
        name: "props".to_owned(),
    }
}

// cite: libcore System.java#getProperties, initProperties
fn system_get_properties(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    if let Some(properties) = call.vm().read_stored_static_field(&properties_field()) {
        return Ok(Some(DexExecutionResult::Value(properties)));
    }
    let vm = call.vm();
    let mut values = Vec::new();
    for key in BOOTSTRAP_PROPERTIES {
        values.push(((*key).to_owned(), system_property(call, key)?));
    }
    for (key, value) in &call.app().system_properties {
        values.push((key.clone(), Some(value.clone())));
    }
    let properties = vm.new_java_object(PROPERTIES, &[], &[], call.depth())?;
    for (key, value) in values {
        if let Some(value) = value {
            set_property(call, &properties, &key, &value)?;
        }
    }
    vm.write_static_field(&properties_field(), properties.clone());
    Ok(Some(DexExecutionResult::Value(properties)))
}

// cite: libcore Properties.java#setProperty
fn set_property(
    call: &FrameworkCall<'_>,
    properties: &DexValue,
    key: &str,
    value: &str,
) -> Result<DexValue> {
    call.vm().call_java_method(
        properties,
        "setProperty",
        &["Ljava/lang/String;", "Ljava/lang/String;"],
        "Ljava/lang/Object;",
        &[DexValue::String(key.into()), DexValue::String(value.into())],
        call.depth(),
    )
}

// cite: libcore System.java#lineSeparator
fn system_line_separator(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(java_text::bootstrap_system_property("line.separator")
        .map(|text| DexExecutionResult::Value(DexValue::String(text.into()))))
}

// cite: libcore System.java#logE, logW, log
fn system_log(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([message, throwable @ ..]) = call.args() else {
        return Ok(None);
    };
    let level = call.method().name.trim_start_matches("log");
    let message = call.vm().string_text(message);
    eprintln!("{level}/System: {}", message.as_deref().unwrap_or("null"));
    if let Some(throwable) = throwable
        .first()
        .filter(|value| call.value_is_object_like(value))
    {
        for line in stack_trace_lines(call, throwable)? {
            eprintln!("{level}/System: {line}");
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore System.java#getProperty
// cite: frameworks-base ActivityThread.java#handleBindApplication
pub(crate) fn system_property(call: &FrameworkCall<'_>, key: &str) -> Result<Option<String>> {
    if let Some(properties) = call.vm().read_stored_static_field(&properties_field()) {
        let value = call.vm().call_java_method(
            &properties,
            "getProperty",
            &["Ljava/lang/String;"],
            "Ljava/lang/String;",
            &[DexValue::String(key.into())],
            call.depth(),
        )?;
        return Ok(call.vm().string_text(&value));
    }
    if let Some(value) = call.app().system_properties.get(key) {
        return Ok(Some(value.clone()));
    }
    if key == "java.io.tmpdir" {
        let vm = call.vm();
        if let Some(path) =
            vm.ensure_private_storage_directory(vm.default_private_storage(), "cache")
        {
            return Ok(Some(path));
        }
    }
    // cite: libcore System.java#initUnchangeableSystemProperties
    if key == "user.name" {
        return Ok(Some(user_name(call)));
    }
    Ok(java_text::bootstrap_system_property(key))
}

pub(crate) fn user_name(call: &FrameworkCall<'_>) -> String {
    let app = call.vm().process_uid() - FIRST_APPLICATION_UID;
    format!("u0_a{app}")
}

// cite: libcore System.java#getProperty
fn system_get_property(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([DexValue::String(key), default_value @ ..]) = call.args() else {
        return Ok(None);
    };
    let value = match system_property(call, key)? {
        Some(value) => DexValue::String(std::rc::Rc::from(value)),
        None => default_value.first().cloned().unwrap_or(DexValue::Null),
    };
    Ok(Some(DexExecutionResult::Value(value)))
}

// cite: libcore System.java#setProperty, checkKey
fn system_set_property(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(DexValue::String(key)), Some(DexValue::String(value))) = (call.arg(0), call.arg(1))
    else {
        return Ok(None);
    };
    if key.is_empty() {
        return Ok(None);
    }
    if let Some(properties) = call.vm().read_stored_static_field(&properties_field()) {
        return set_property(call, &properties, key, value)
            .map(|previous| Some(DexExecutionResult::Value(previous)));
    }
    let previous = call
        .app_mut()
        .system_properties
        .insert(key.to_string(), value.to_string());
    Ok(Some(DexExecutionResult::Value(
        previous.map_or(DexValue::Null, |text| {
            DexValue::String(std::rc::Rc::from(text))
        }),
    )))
}

fn system_arraycopy(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().system_arraycopy(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn system_gc(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore System.java#loadLibrary
// cite: libcore Runtime.java#loadLibrary0
fn system_load_library(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(arg) = call.arg(0) else {
        return Ok(None);
    };
    let libname = call.vm().string_text(arg).unwrap_or_default();
    let Err(reason) = call.vm().load_native_library(&libname) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let exception = call.alloc_object("Ljava/lang/UnsatisfiedLinkError;");
    let detail_field = crate::dex::DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };
    call.vm().write_stored_instance_field(
        &exception,
        &detail_field,
        DexValue::String(std::rc::Rc::from(reason)),
    );
    Ok(Some(DexExecutionResult::Throw(exception)))
}

fn system_identity_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::object_hash_code(invocation).map(DexExecutionResult::Int))
}

fn runtime_get_runtime(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        std::rc::Rc::from("Ljava/lang/Runtime;.bootstrap"),
    ))))
}

const HEAP_GROWTH_LIMIT_BYTES: i64 =
    crate::framework::android::app::activity_manager::HEAP_GROWTH_LIMIT_MEGABYTES as i64
        * 1024
        * 1024;

fn runtime_max_memory(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        HEAP_GROWTH_LIMIT_BYTES,
    ))))
}

fn runtime_total_memory(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let allocated = call.vm().allocated_array_bytes() as i64;
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        allocated.max(HEAP_GROWTH_LIMIT_BYTES),
    ))))
}

fn runtime_free_memory(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let allocated = call.vm().allocated_array_bytes() as i64;
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        (HEAP_GROWTH_LIMIT_BYTES - allocated).max(0),
    ))))
}

fn runtime_available_processors(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(
        java_text::runtime_available_processors(),
    )))
}

fn double(value: f64) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::Long(value.to_bits() as i64))
}
