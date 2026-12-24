use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::{
    primitives_impl as java_primitives, reflect_impl as reflection,
};
use crate::framework::java::text::impls as java_text;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, MethodSpec, StaticFieldSpec,
    StaticFieldValue, ACC_FINAL, ACC_PUBLIC,
};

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
];

fn system_out(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/io/PrintStream;:System.out",
    )))
}

fn system_err(_ctx: &FrameworkFieldContext<'_>) -> Option<DexValue> {
    Some(DexValue::Reference(std::rc::Rc::from(
        "Ljava/io/PrintStream;:System.err",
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

fn system_get_property(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    // cite: libcore System.java#getProperty
    if let Some(DexValue::String(key)) = invocation.arguments.first() {
        if let Some(value) = call.app().system_properties.get(key.as_ref()) {
            return Ok(Some(DexExecutionResult::Value(DexValue::String(
                std::rc::Rc::from(value.as_str()),
            ))));
        }
    }
    // cite: frameworks-base ActivityThread.java#handleBindApplication
    if let Some(DexValue::String(key)) = invocation.arguments.first() {
        if key.as_ref() == "java.io.tmpdir" {
            let vm = call.vm();
            if let Some(path) =
                vm.ensure_private_storage_directory(vm.default_private_storage(), "cache")
            {
                return Ok(Some(DexExecutionResult::Value(DexValue::String(
                    std::rc::Rc::from(path),
                ))));
            }
        }
    }
    Ok(java_text::system_get_property(invocation).map(DexExecutionResult::Value))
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

fn math_floor_div_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some((x, y)) = java_primitives::math_two_longs(invocation) else {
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
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some((x, y)) = java_primitives::math_two_longs(invocation) else {
        return Ok(None);
    };
    if y == 0 {
        return Ok(Some(divide_by_zero(call)));
    }
    let remainder = x.wrapping_rem(y);
    let adjust = remainder != 0 && (remainder ^ y) < 0;
    Ok(Some(DexExecutionResult::Value(DexValue::Long(if adjust {
        remainder + y
    } else {
        remainder
    }))))
}

fn divide_by_zero(call: &FrameworkCall<'_>) -> DexExecutionResult {
    crate::framework::java::net::errors::throw(call, "Ljava/lang/ArithmeticException;", "/ by zero")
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
