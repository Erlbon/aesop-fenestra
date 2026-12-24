use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::java::lang::throwable::stack_trace_lines;
use crate::framework::java::lang::{
    primitives_impl as java_primitives, reflect_impl as reflection,
};
use crate::framework::java::net::errors::throw;
use crate::framework::java::text::impls as java_text;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_FINAL, ACC_PUBLIC,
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
];

const MATH_METHODS: &[MethodSpec] = &[
    // cite: libcore Math.java#random
    MethodSpec {
        name: "random",
        proto: "()D",
        handler: crate::framework::java::security::secure_random::next_double,
    },
    MethodSpec {
        name: "min",
        proto: "(II)I",
        handler: math_min_int,
    },
    MethodSpec {
        name: "min",
        proto: "(JJ)J",
        handler: math_min_long,
    },
    MethodSpec {
        name: "min",
        proto: "(FF)F",
        handler: math_min_float,
    },
    MethodSpec {
        name: "max",
        proto: "(II)I",
        handler: math_max_int,
    },
    MethodSpec {
        name: "max",
        proto: "(JJ)J",
        handler: math_max_long,
    },
    MethodSpec {
        name: "max",
        proto: "(FF)F",
        handler: math_max_float,
    },
    MethodSpec {
        name: "max",
        proto: "(DD)D",
        handler: math_max_double,
    },
    MethodSpec {
        name: "min",
        proto: "(DD)D",
        handler: math_min_double,
    },
    MethodSpec {
        name: "atan2",
        proto: "(DD)D",
        handler: math_atan2_double,
    },
    MethodSpec {
        name: "round",
        proto: "(F)I",
        handler: math_round_float,
    },
    MethodSpec {
        name: "round",
        proto: "(D)J",
        handler: math_round_double,
    },
    MethodSpec {
        name: "signum",
        proto: "(F)F",
        handler: math_signum_float,
    },
    MethodSpec {
        name: "abs",
        proto: "(I)I",
        handler: math_abs_int,
    },
    MethodSpec {
        name: "abs",
        proto: "(J)J",
        handler: math_abs_long,
    },
    // cite: libcore Math.java#floorDiv, floorMod
    MethodSpec {
        name: "floorDiv",
        proto: "(JJ)J",
        handler: math_floor_div_long,
    },
    MethodSpec {
        name: "floorMod",
        proto: "(JJ)J",
        handler: math_floor_mod_long,
    },
    MethodSpec {
        name: "floorDiv",
        proto: "(JI)J",
        handler: math_floor_div_long,
    },
    MethodSpec {
        name: "floorMod",
        proto: "(II)I",
        handler: math_floor_mod_int,
    },
    MethodSpec {
        name: "floorMod",
        proto: "(JI)I",
        handler: math_floor_mod_int,
    },
    // cite: libcore Math.java#addExact, subtractExact, multiplyExact, toIntExact
    MethodSpec {
        name: "addExact",
        proto: "(II)I",
        handler: math_add_exact_int,
    },
    MethodSpec {
        name: "addExact",
        proto: "(JJ)J",
        handler: math_add_exact_long,
    },
    MethodSpec {
        name: "subtractExact",
        proto: "(II)I",
        handler: math_subtract_exact_int,
    },
    MethodSpec {
        name: "subtractExact",
        proto: "(JJ)J",
        handler: math_subtract_exact_long,
    },
    MethodSpec {
        name: "multiplyExact",
        proto: "(II)I",
        handler: math_multiply_exact_int,
    },
    MethodSpec {
        name: "multiplyExact",
        proto: "(JI)J",
        handler: math_multiply_exact_long,
    },
    MethodSpec {
        name: "multiplyExact",
        proto: "(JJ)J",
        handler: math_multiply_exact_long,
    },
    MethodSpec {
        name: "toIntExact",
        proto: "(J)I",
        handler: math_to_int_exact,
    },
    MethodSpec {
        name: "abs",
        proto: "(F)F",
        handler: math_abs_float,
    },
    MethodSpec {
        name: "abs",
        proto: "(D)D",
        handler: math_abs_double,
    },
    MethodSpec {
        name: "ceil",
        proto: "(D)D",
        handler: math_ceil_double,
    },
    MethodSpec {
        name: "floor",
        proto: "(D)D",
        handler: math_floor_double,
    },
    MethodSpec {
        name: "rint",
        proto: "(D)D",
        handler: math_rint_double,
    },
    MethodSpec {
        name: "log",
        proto: "(D)D",
        handler: math_log_double,
    },
    MethodSpec {
        name: "exp",
        proto: "(D)D",
        handler: math_exp_double,
    },
    MethodSpec {
        name: "log10",
        proto: "(D)D",
        handler: math_log10_double,
    },
    MethodSpec {
        name: "ulp",
        proto: "(D)D",
        handler: math_ulp_double,
    },
    // cite: libcore Math.java#getExponent, nextUp, nextDown, scalb, IEEEremainder
    MethodSpec {
        name: "getExponent",
        proto: "(D)I",
        handler: |call| {
            Ok(double_argument(call)
                .map(|value| DexExecutionResult::Int(java_primitives::binary_exponent(value))))
        },
    },
    MethodSpec {
        name: "nextUp",
        proto: "(D)D",
        handler: |call| Ok(double_argument(call).map(|value| double(value.next_up()))),
    },
    MethodSpec {
        name: "nextDown",
        proto: "(D)D",
        handler: |call| Ok(double_argument(call).map(|value| double(value.next_down()))),
    },
    MethodSpec {
        name: "scalb",
        proto: "(DI)D",
        handler: |call| Ok(double_bits(call, java_primitives::math_scalb_double)),
    },
    MethodSpec {
        name: "IEEEremainder",
        proto: "(DD)D",
        handler: |call| Ok(double_bits(call, java_primitives::math_ieee_remainder)),
    },
    MethodSpec {
        name: "sqrt",
        proto: "(D)D",
        handler: math_sqrt_double,
    },
    MethodSpec {
        name: "toRadians",
        proto: "(D)D",
        handler: math_to_radians_double,
    },
    MethodSpec {
        name: "toDegrees",
        proto: "(D)D",
        handler: math_to_degrees_double,
    },
    MethodSpec {
        name: "sin",
        proto: "(D)D",
        handler: math_sin_double,
    },
    MethodSpec {
        name: "asin",
        proto: "(D)D",
        handler: math_asin_double,
    },
    MethodSpec {
        name: "cos",
        proto: "(D)D",
        handler: math_cos_double,
    },
    MethodSpec {
        name: "acos",
        proto: "(D)D",
        handler: math_acos_double,
    },
    MethodSpec {
        name: "tan",
        proto: "(D)D",
        handler: math_tan_double,
    },
    MethodSpec {
        name: "atan",
        proto: "(D)D",
        handler: math_atan_double,
    },
    MethodSpec {
        name: "pow",
        proto: "(DD)D",
        handler: math_pow_double,
    },
    MethodSpec {
        name: "hypot",
        proto: "(DD)D",
        handler: math_hypot_double,
    },
];

// cite: libcore System.java#System, out, err
// cite: libcore Runtime.java#Runtime
// cite: libcore Math.java#Math
// cite: libcore StrictMath.java#StrictMath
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
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Math;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: MATH_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/StrictMath;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore StrictMath.java#log, sqrt
            MethodSpec {
                name: "log",
                proto: "(D)D",
                handler: strict_math_log,
            },
            MethodSpec {
                name: "sqrt",
                proto: "(D)D",
                handler: math_sqrt_double,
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
    Ok(java_text::bootstrap_system_property(key))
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
    let exception = call.alloc_object("Ljava/lang/UnsatisfiedLinkError;");
    let detail_field = crate::dex::DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };
    call.vm().write_stored_instance_field(
        &exception,
        &detail_field,
        DexValue::String(std::rc::Rc::from(format!(
            "couldn't find \"lib{libname}.so\""
        ))),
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

fn runtime_max_memory(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        i64::from(crate::framework::android::app::activity_manager::HEAP_GROWTH_LIMIT_MEGABYTES)
            * 1024
            * 1024,
    ))))
}

fn runtime_available_processors(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Int(
        java_text::runtime_available_processors(),
    )))
}

fn math_min_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_min_int(invocation).map(DexExecutionResult::Int))
}

fn math_min_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_min_long(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_min_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_min_float(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn math_max_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_max_int(invocation).map(DexExecutionResult::Int))
}

fn math_max_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_max_long(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_max_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_max_float(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn math_max_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_max_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_min_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_min_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_atan2_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_atan2_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_round_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_round_float(invocation).map(DexExecutionResult::Int))
}

fn math_round_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_round_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_signum_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_signum_float(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn math_abs_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_abs_int(invocation).map(DexExecutionResult::Int))
}

fn math_abs_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore Math.java#abs
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::single_long_argument(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value.wrapping_abs()))))
}

fn integer_pair_arguments(call: &FrameworkCall<'_>) -> Option<(i64, i64)> {
    match call.args()? {
        [DexValue::Int(x), DexValue::Int(y)] => Some((i64::from(*x), i64::from(*y))),
        [DexValue::Long(x), DexValue::Long(_), DexValue::Int(y)] => Some((*x, i64::from(*y))),
        [DexValue::Long(x), DexValue::Long(_), DexValue::Long(y), DexValue::Long(_)] => {
            Some((*x, *y))
        }
        _ => None,
    }
}

fn floor_mod(x: i64, y: i64) -> i64 {
    let remainder = x.wrapping_rem(y);
    if remainder != 0 && (remainder ^ y) < 0 {
        remainder + y
    } else {
        remainder
    }
}

// cite: libcore Math.java#floorMod
fn math_floor_mod_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((x, y)) = integer_pair_arguments(call) else {
        return Ok(None);
    };
    if y == 0 {
        return Ok(Some(divide_by_zero(call)));
    }
    Ok(Some(DexExecutionResult::Int(floor_mod(x, y) as i32)))
}

fn exact_int(call: &FrameworkCall<'_>, value: i64) -> DexExecutionResult {
    match i32::try_from(value) {
        Ok(value) => DexExecutionResult::Int(value),
        Err(_) => throw(call, "Ljava/lang/ArithmeticException;", "integer overflow"),
    }
}

fn exact_long(call: &FrameworkCall<'_>, value: Option<i64>) -> DexExecutionResult {
    match value {
        Some(value) => DexExecutionResult::Value(DexValue::Long(value)),
        None => throw(call, "Ljava/lang/ArithmeticException;", "long overflow"),
    }
}

// cite: libcore Math.java#addExact
fn math_add_exact_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(integer_pair_arguments(call).map(|(x, y)| exact_int(call, x + y)))
}

// cite: libcore Math.java#addExact
fn math_add_exact_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(integer_pair_arguments(call).map(|(x, y)| exact_long(call, x.checked_add(y))))
}

// cite: libcore Math.java#subtractExact
fn math_subtract_exact_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(integer_pair_arguments(call).map(|(x, y)| exact_int(call, x - y)))
}

// cite: libcore Math.java#subtractExact
fn math_subtract_exact_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(integer_pair_arguments(call).map(|(x, y)| exact_long(call, x.checked_sub(y))))
}

// cite: libcore Math.java#multiplyExact
fn math_multiply_exact_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(integer_pair_arguments(call).map(|(x, y)| exact_int(call, x * y)))
}

// cite: libcore Math.java#multiplyExact
fn math_multiply_exact_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(integer_pair_arguments(call).map(|(x, y)| exact_long(call, x.checked_mul(y))))
}

// cite: libcore Math.java#toIntExact
fn math_to_int_exact(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::Long(value)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(exact_int(call, *value)))
}

fn math_floor_div_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((x, y)) = integer_pair_arguments(call) else {
        return Ok(None);
    };
    if y == 0 {
        return Ok(Some(divide_by_zero(call)));
    }
    let quotient = x.wrapping_div(y);
    let adjust = i64::from((x ^ y) < 0 && quotient.wrapping_mul(y) != x);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(
        quotient - adjust,
    ))))
}

fn math_floor_mod_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some((x, y)) = integer_pair_arguments(call) else {
        return Ok(None);
    };
    if y == 0 {
        return Ok(Some(divide_by_zero(call)));
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Long(floor_mod(
        x, y,
    )))))
}

// cite: libcore ArithmeticException.java#ArithmeticException
pub(super) fn divide_by_zero(call: &FrameworkCall<'_>) -> DexExecutionResult {
    throw(call, "Ljava/lang/ArithmeticException;", "divide by zero")
}

// cite: libcore StrictMath.java#log
fn strict_math_log(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .invocation()
        .and_then(java_primitives::single_double_argument)
        .map(|value| {
            let bits = java_primitives::strict_math_log(value).to_bits();
            DexExecutionResult::Value(DexValue::Long(bits as i64))
        }))
}

fn math_abs_float(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_abs_float(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Float(value))))
}

fn math_abs_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_abs_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_ceil_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_ceil_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_floor_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_floor_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_rint_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_rint_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_log_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_log_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_exp_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_exp_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_log10_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_log10_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn double_argument(call: &FrameworkCall<'_>) -> Option<f64> {
    java_primitives::single_double_argument(call.invocation()?)
}

fn double(value: f64) -> DexExecutionResult {
    DexExecutionResult::Value(DexValue::Long(value.to_bits() as i64))
}

fn double_bits(
    call: &FrameworkCall<'_>,
    compute: fn(&DexInvocation) -> Option<i64>,
) -> Option<DexExecutionResult> {
    compute(call.invocation()?).map(|bits| DexExecutionResult::Value(DexValue::Long(bits)))
}

fn math_ulp_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_ulp_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_sqrt_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_sqrt_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_to_radians_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_to_radians_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_to_degrees_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_to_degrees_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_sin_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_sin_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_asin_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_asin_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_cos_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_cos_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_acos_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_acos_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_tan_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_tan_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_atan_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_atan_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_pow_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_pow_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn math_hypot_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(java_primitives::math_hypot_double(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}
