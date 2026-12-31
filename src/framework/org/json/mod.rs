mod json_impl;
use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::prelude::{boxed_double_reference_value, boxed_float_reference_value};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};
use json_impl::json_coerce_to_string;

const JSON_OBJECT_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Map;)V",
        handler: json_object_init_map,
    },
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: json_object_init_string,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/String;I)Lorg/json/JSONObject;",
        handler: json_object_put_value,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/String;J)Lorg/json/JSONObject;",
        handler: json_object_put_long,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/String;Ljava/lang/Object;)Lorg/json/JSONObject;",
        handler: json_object_put_value,
    },
    MethodSpec {
        name: "length",
        proto: "()I",
        handler: json_object_length,
    },
    MethodSpec {
        name: "isNull",
        proto: "(Ljava/lang/String;)Z",
        handler: json_object_is_null,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: json_object_to_string,
    },
    // cite: libcore JSONObject.java#getJSONObject
    MethodSpec {
        name: "getJSONObject",
        proto: "(Ljava/lang/String;)Lorg/json/JSONObject;",
        handler: json_object_get_json_object,
    },
    MethodSpec {
        name: "getJSONArray",
        proto: "(Ljava/lang/String;)Lorg/json/JSONArray;",
        handler: json_object_get_json_array,
    },
    MethodSpec {
        name: "optJSONArray",
        proto: "(Ljava/lang/String;)Lorg/json/JSONArray;",
        handler: json_object_opt_json_array,
    },
    MethodSpec {
        name: "has",
        proto: "(Ljava/lang/String;)Z",
        handler: json_object_has,
    },
    MethodSpec {
        name: "getString",
        proto: "(Ljava/lang/String;)Ljava/lang/String;",
        handler: json_object_get_string,
    },
    MethodSpec {
        name: "optString",
        proto: "(Ljava/lang/String;)Ljava/lang/String;",
        handler: json_object_opt_string,
    },
    MethodSpec {
        name: "optString",
        proto: "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        handler: json_object_opt_string_default,
    },
    // cite: libcore JSONObject.java#getInt, optInt, getLong, optLong
    MethodSpec {
        name: "getInt",
        proto: "(Ljava/lang/String;)I",
        handler: json_object_get_int,
    },
    MethodSpec {
        name: "optInt",
        proto: "(Ljava/lang/String;)I",
        handler: json_object_opt_int,
    },
    MethodSpec {
        name: "optInt",
        proto: "(Ljava/lang/String;I)I",
        handler: json_object_opt_int_default,
    },
    MethodSpec {
        name: "getLong",
        proto: "(Ljava/lang/String;)J",
        handler: json_object_get_long,
    },
    MethodSpec {
        name: "optLong",
        proto: "(Ljava/lang/String;)J",
        handler: json_object_opt_long,
    },
    MethodSpec {
        name: "optLong",
        proto: "(Ljava/lang/String;J)J",
        handler: json_object_opt_long_default,
    },
    // cite: libcore JSONObject.java#optDouble
    MethodSpec {
        name: "optDouble",
        proto: "(Ljava/lang/String;)D",
        handler: json_object_opt_double,
    },
    MethodSpec {
        name: "optDouble",
        proto: "(Ljava/lang/String;D)D",
        handler: json_object_opt_double_default,
    },
];

const JSON_ARRAY_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "<init>",
        proto: "()V",
        handler: void_noop,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/util/Collection;)V",
        handler: json_array_init_collection,
    },
    MethodSpec {
        name: "<init>",
        proto: "(Ljava/lang/String;)V",
        handler: json_array_init_string,
    },
    MethodSpec {
        name: "getJSONObject",
        proto: "(I)Lorg/json/JSONObject;",
        handler: json_array_get_json_object,
    },
    MethodSpec {
        name: "optJSONObject",
        proto: "(I)Lorg/json/JSONObject;",
        handler: json_array_opt_json_object,
    },
    MethodSpec {
        name: "getString",
        proto: "(I)Ljava/lang/String;",
        handler: json_array_get_string,
    },
    MethodSpec {
        name: "optString",
        proto: "(I)Ljava/lang/String;",
        handler: json_array_get_string,
    },
    MethodSpec {
        name: "isNull",
        proto: "(I)Z",
        handler: json_array_is_null,
    },
    MethodSpec {
        name: "put",
        proto: "(Ljava/lang/Object;)Lorg/json/JSONArray;",
        handler: json_array_put,
    },
    MethodSpec {
        name: "length",
        proto: "()I",
        handler: json_array_length,
    },
    MethodSpec {
        name: "toString",
        proto: "()Ljava/lang/String;",
        handler: json_array_to_string,
    },
];

// cite: libcore JSONObject.java#JSONObject
// cite: libcore JSONArray.java#JSONArray
// cite: libcore JSONException.java#JSONException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Lorg/json/JSONObject;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: JSON_OBJECT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Lorg/json/JSONArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: JSON_ARRAY_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Lorg/json/JSONException;",
        superclass: Some("Ljava/lang/Exception;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn void_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn json_object_init_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#JSONObject
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().init_json_object_from_string(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore JSONObject.java#JSONObject
fn json_object_init_map(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([object, map]) = call.args() else {
        return Ok(None);
    };
    let done = export!(call
        .vm()
        .initialize_json_object_from_map(object, map, call.depth()));
    Ok(done.map(|()| DexExecutionResult::Void))
}

fn json_object_put_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#put
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_json_object_value(invocation)
        .map(DexExecutionResult::Value))
}

fn json_object_put_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#put
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .write_json_object_long(invocation)
        .map(DexExecutionResult::Value))
}

fn json_object_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#length
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_object_length(invocation)
        .map(DexExecutionResult::Int))
}

fn json_object_is_null(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#isNull
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_object_is_null(invocation)
        .map(DexExecutionResult::Int))
}

fn json_object_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#toString
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_object_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn json_object_get_json_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#getJSONArray
    Ok(json_object_child(call, "Lorg/json/JSONArray;", false))
}

fn json_object_opt_json_array(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#optJSONArray
    Ok(json_object_child(call, "Lorg/json/JSONArray;", true))
}

fn json_object_get_json_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(json_object_child(call, "Lorg/json/JSONObject;", false))
}

fn json_object_child(
    call: &FrameworkCall<'_>,
    class_descriptor: &str,
    optional: bool,
) -> Option<DexExecutionResult> {
    let invocation = call.invocation()?;
    let DexValue::String(entry_key) = invocation.arguments.get(1)? else {
        return None;
    };
    let entry_key = entry_key.clone();
    match call.vm().json_object_get_value(invocation) {
        Some(DexValue::Object(object)) if object.class_descriptor.as_ref() == class_descriptor => {
            Some(DexExecutionResult::Value(DexValue::Object(object)))
        }
        _ if optional => Some(DexExecutionResult::Value(DexValue::Null)),
        _ => Some(DexExecutionResult::Throw(json_exception(
            call,
            &format!("No value for {entry_key}"),
        ))),
    }
}

fn json_object_has(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#has
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let present = call.vm().json_object_get_value(invocation).is_some();
    Ok(Some(DexExecutionResult::Int(i32::from(present))))
}

fn json_object_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#getString
    Ok(json_object_string(call, false, None))
}

fn json_object_opt_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#optString
    Ok(json_object_string(call, true, None))
}

fn json_object_opt_string_default(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#optString
    let fallback = match call.arg(2) {
        Some(DexValue::String(s)) => Some(s.to_string()),
        Some(DexValue::Null) => None,
        _ => Some(String::new()),
    };
    Ok(json_object_string(call, true, Some(fallback)))
}

fn json_object_string(
    call: &FrameworkCall<'_>,
    optional: bool,
    explicit_fallback: Option<Option<String>>,
) -> Option<DexExecutionResult> {
    let invocation = call.invocation()?;
    let DexValue::String(entry_key) = invocation.arguments.get(1)? else {
        return None;
    };
    let entry_key = entry_key.clone();
    let value = call
        .vm()
        .json_object_get_value(invocation)
        .as_ref()
        .and_then(json_coerce_to_string);
    match value {
        Some(value) => Some(DexExecutionResult::Value(DexValue::String(
            std::rc::Rc::from(value),
        ))),
        None if optional => match explicit_fallback {
            Some(Some(fallback)) => Some(DexExecutionResult::Value(DexValue::String(
                std::rc::Rc::from(fallback),
            ))),
            Some(None) => Some(DexExecutionResult::Value(DexValue::Null)),
            None => Some(DexExecutionResult::Value(DexValue::String(
                std::rc::Rc::from(String::new()),
            ))),
        },
        None => Some(DexExecutionResult::Throw(json_exception(
            call,
            &format!("No value for {entry_key}"),
        ))),
    }
}

fn json_array_init_collection(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#JSONArray
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let done = export!(call
        .vm()
        .init_json_array_from_collection(invocation, call.depth()));
    Ok(done.map(|()| DexExecutionResult::Void))
}

fn json_array_init_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#JSONArray
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().init_json_array_from_string(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn json_array_get_json_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#getJSONObject
    Ok(json_array_json_object(call, false))
}

fn json_array_opt_json_object(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#optJSONObject
    Ok(json_array_json_object(call, true))
}

fn json_array_json_object(call: &FrameworkCall<'_>, optional: bool) -> Option<DexExecutionResult> {
    let invocation = call.invocation()?;
    let DexValue::Int(index) = invocation.arguments.get(1)? else {
        return None;
    };
    let index = *index;
    match call.vm().json_array_get_value(invocation) {
        Some(DexValue::Object(object))
            if object.class_descriptor == std::rc::Rc::from("Lorg/json/JSONObject;") =>
        {
            Some(DexExecutionResult::Value(DexValue::Object(object)))
        }
        _ if optional => Some(DexExecutionResult::Value(DexValue::Null)),
        _ => Some(DexExecutionResult::Throw(json_exception(
            call,
            &format!("No value at index {index}"),
        ))),
    }
}

fn json_array_get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#getString, optString
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_array_get_string(invocation)
        .map(DexExecutionResult::Value))
}

fn json_array_is_null(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#isNull
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_array_is_null(invocation)
        .map(DexExecutionResult::Int))
}

fn json_array_put(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#put
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_array_put_value(invocation)
        .map(DexExecutionResult::Value))
}

fn json_array_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#length
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_array_length(invocation)
        .map(DexExecutionResult::Int))
}

fn json_array_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONArray.java#toString
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .json_array_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn json_object_get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#getInt
    // cite: libcore JSON.java#toInteger, typeMismatch
    Ok(json_object_int(call, None))
}

fn json_object_opt_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#optInt
    Ok(json_object_int(call, Some(0)))
}

fn json_object_opt_int_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#optInt
    let fallback = match call.arg(2) {
        Some(DexValue::Int(v)) => *v,
        _ => 0,
    };
    Ok(json_object_int(call, Some(fallback)))
}

fn json_object_int(call: &FrameworkCall<'_>, fallback: Option<i32>) -> Option<DexExecutionResult> {
    let invocation = call.invocation()?;
    let entry_key = match invocation.arguments.get(1)? {
        DexValue::String(key) => key.clone(),
        DexValue::Null => {
            return match fallback {
                Some(default) => Some(DexExecutionResult::Int(default)),
                None => Some(DexExecutionResult::Throw(json_exception(
                    call,
                    "No value for null",
                ))),
            };
        }
        _ => return None,
    };
    let Some(raw) = call.vm().json_object_get_value(invocation) else {
        return match fallback {
            Some(default) => Some(DexExecutionResult::Int(default)),
            None => Some(DexExecutionResult::Throw(json_exception(
                call,
                &format!("No value for {entry_key}"),
            ))),
        };
    };
    match json_coerce_to_i32(call, &raw) {
        Some(v) => Some(DexExecutionResult::Int(v)),
        None => match fallback {
            Some(default) => Some(DexExecutionResult::Int(default)),
            None => Some(DexExecutionResult::Throw(json_exception(
                call,
                &format!("Value at {entry_key} cannot be converted to int"),
            ))),
        },
    }
}

fn json_object_get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#getLong
    // cite: libcore JSON.java#toLong, typeMismatch
    Ok(json_object_long(call, None))
}

fn json_object_opt_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#optLong
    Ok(json_object_long(call, Some(0)))
}

fn json_object_opt_long_default(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    // cite: libcore JSONObject.java#optLong
    let fallback = match call.arg(2) {
        Some(DexValue::Long(v)) => *v,
        Some(DexValue::Int(v)) => i64::from(*v),
        _ => 0,
    };
    Ok(json_object_long(call, Some(fallback)))
}

fn json_object_long(call: &FrameworkCall<'_>, fallback: Option<i64>) -> Option<DexExecutionResult> {
    let invocation = call.invocation()?;
    let entry_key = match invocation.arguments.get(1)? {
        DexValue::String(key) => key.clone(),
        DexValue::Null => {
            return match fallback {
                Some(default) => Some(DexExecutionResult::Value(DexValue::Long(default))),
                None => Some(DexExecutionResult::Throw(json_exception(
                    call,
                    "No value for null",
                ))),
            };
        }
        _ => return None,
    };
    let Some(raw) = call.vm().json_object_get_value(invocation) else {
        return match fallback {
            Some(default) => Some(DexExecutionResult::Value(DexValue::Long(default))),
            None => Some(DexExecutionResult::Throw(json_exception(
                call,
                &format!("No value for {entry_key}"),
            ))),
        };
    };
    match json_coerce_to_i64(call, &raw) {
        Some(v) => Some(DexExecutionResult::Value(DexValue::Long(v))),
        None => match fallback {
            Some(default) => Some(DexExecutionResult::Value(DexValue::Long(default))),
            None => Some(DexExecutionResult::Throw(json_exception(
                call,
                &format!("Value at {entry_key} cannot be converted to long"),
            ))),
        },
    }
}

fn json_object_opt_double(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(json_object_double(call, f64::NAN))
}

fn json_object_opt_double_default(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let fallback = match call.arg(2) {
        Some(DexValue::Long(bits)) => f64::from_bits(*bits as u64),
        Some(DexValue::Int(0)) => 0.0,
        _ => return Ok(None),
    };
    Ok(json_object_double(call, fallback))
}

// cite: libcore JSON.java#toDouble
fn json_object_double(call: &FrameworkCall<'_>, fallback: f64) -> Option<DexExecutionResult> {
    let invocation = call.invocation()?;
    let number = match call.vm().json_object_get_value(invocation) {
        Some(DexValue::Int(value)) => Some(f64::from(value)),
        Some(DexValue::Long(value)) => Some(value as f64),
        Some(DexValue::Float(value)) => Some(f64::from(value)),
        Some(DexValue::String(text)) => text.trim().parse().ok(),
        Some(DexValue::Reference(reference)) => json_reference_number_f64(&reference),
        _ => None,
    };
    let bits = number.unwrap_or(fallback).to_bits() as i64;
    Some(DexExecutionResult::Value(DexValue::Long(bits)))
}

fn parse_java_finite_f64(text: &str) -> Option<f64> {
    let trimmed = text.trim();
    let v = trimmed.parse::<f64>().ok()?;
    v.is_finite().then_some(v)
}

fn json_reference_number_f64(reference: &str) -> Option<f64> {
    if let Some(s) = reference.strip_prefix("Ljava/lang/Integer;:") {
        return s.parse::<i32>().ok().map(f64::from);
    }
    if let Some(s) = reference.strip_prefix("Ljava/lang/Long;:") {
        return s.parse::<i64>().ok().map(|n| n as f64);
    }
    if let Some(s) = reference.strip_prefix("Ljava/lang/Short;:") {
        return s.parse::<i16>().ok().map(f64::from);
    }
    if let Some(s) = reference.strip_prefix("Ljava/lang/Byte;:") {
        return s.parse::<i8>().ok().map(f64::from);
    }
    boxed_double_reference_value(reference)
        .map(|bits| f64::from_bits(bits as u64))
        .or_else(|| boxed_float_reference_value(reference).map(f64::from))
}

// cite: libcore JSON.java#toInteger
fn json_coerce_to_i32(call: &FrameworkCall<'_>, value: &DexValue) -> Option<i32> {
    match value {
        DexValue::Int(v) => Some(*v),
        DexValue::Long(v) => Some(*v as i32),
        DexValue::Float(v) => Some(*v as i32),
        DexValue::String(text) => parse_java_finite_f64(text).map(|v| v as i32),
        DexValue::Reference(reference) => {
            if let Some(s) = reference.strip_prefix("Ljava/lang/Integer;:") {
                return s.parse::<i32>().ok();
            }
            if let Some(s) = reference.strip_prefix("Ljava/lang/Long;:") {
                return s.parse::<i64>().ok().map(|n| n as i32);
            }
            if let Some(s) = reference.strip_prefix("Ljava/lang/Short;:") {
                return s.parse::<i16>().ok().map(i32::from);
            }
            if let Some(s) = reference.strip_prefix("Ljava/lang/Byte;:") {
                return s.parse::<i8>().ok().map(i32::from);
            }
            json_reference_number_f64(reference).map(|v| v as i32)
        }
        DexValue::Object(obj) => match obj.class_descriptor.as_ref() {
            "Ljava/lang/Integer;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Integer;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "I".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Int(n) => Some(n),
                    _ => None,
                }),
            "Ljava/lang/Long;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Long;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "J".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Long(n) => Some(n as i32),
                    _ => None,
                }),
            "Ljava/lang/Float;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Float;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "F".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Float(n) => Some(n as i32),
                    _ => None,
                }),
            "Ljava/lang/Double;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Double;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "D".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Long(bits) => Some(f64::from_bits(bits as u64) as i32),
                    _ => None,
                }),
            _ => None,
        },
        DexValue::Null | DexValue::Uninitialized => None,
    }
}

// cite: libcore JSON.java#toLong
fn json_coerce_to_i64(call: &FrameworkCall<'_>, value: &DexValue) -> Option<i64> {
    match value {
        DexValue::Long(v) => Some(*v),
        DexValue::Int(v) => Some(i64::from(*v)),
        DexValue::Float(v) => Some(*v as i64),
        DexValue::String(text) => parse_java_finite_f64(text).map(|v| v as i64),
        DexValue::Reference(reference) => {
            if let Some(s) = reference.strip_prefix("Ljava/lang/Long;:") {
                return s.parse::<i64>().ok();
            }
            if let Some(s) = reference.strip_prefix("Ljava/lang/Integer;:") {
                return s.parse::<i32>().ok().map(i64::from);
            }
            if let Some(s) = reference.strip_prefix("Ljava/lang/Short;:") {
                return s.parse::<i16>().ok().map(i64::from);
            }
            if let Some(s) = reference.strip_prefix("Ljava/lang/Byte;:") {
                return s.parse::<i8>().ok().map(i64::from);
            }
            json_reference_number_f64(reference).map(|v| v as i64)
        }
        DexValue::Object(obj) => match obj.class_descriptor.as_ref() {
            "Ljava/lang/Long;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Long;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "J".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Long(n) => Some(n),
                    _ => None,
                }),
            "Ljava/lang/Integer;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Integer;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "I".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Int(n) => Some(i64::from(n)),
                    _ => None,
                }),
            "Ljava/lang/Float;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Float;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "F".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Float(n) => Some(n as i64),
                    _ => None,
                }),
            "Ljava/lang/Double;" => call
                .vm()
                .read_stored_instance_field(
                    value,
                    &DexFieldId {
                        class_descriptor: "Ljava/lang/Double;".to_owned(),
                        name: "value".to_owned(),
                        type_descriptor: "D".to_owned(),
                    },
                )
                .and_then(|v| match v {
                    DexValue::Long(bits) => Some(f64::from_bits(bits as u64) as i64),
                    _ => None,
                }),
            _ => None,
        },
        DexValue::Null | DexValue::Uninitialized => None,
    }
}

fn json_exception(call: &FrameworkCall<'_>, message: &str) -> DexValue {
    let exception = call
        .vm()
        .allocate_object("Lorg/json/JSONException;".to_owned());
    call.vm().write_stored_instance_field(
        &exception,
        &DexFieldId {
            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
            type_descriptor: "Ljava/lang/String;".to_owned(),
            name: "detailMessage".to_owned(),
        },
        DexValue::String(std::rc::Rc::from(message.to_owned())),
    );
    exception
}
