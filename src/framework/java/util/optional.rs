use crate::dex::{DexFieldId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexGeneratedException, DexValue};
use crate::error::Result;
use crate::framework::java::util::stream::invoke_guest_callback;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_FINAL, ACC_PUBLIC};

const OPTIONAL: &str = "Ljava/util/Optional;";

// cite: libcore Optional.java#Optional, empty, of, ofNullable, get, isPresent, orElse, ifPresent
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: OPTIONAL,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "empty",
            proto: "()Ljava/util/Optional;",
            handler: empty,
        },
        MethodSpec {
            name: "of",
            proto: "(Ljava/lang/Object;)Ljava/util/Optional;",
            handler: of,
        },
        MethodSpec {
            name: "ofNullable",
            proto: "(Ljava/lang/Object;)Ljava/util/Optional;",
            handler: of_nullable,
        },
        MethodSpec {
            name: "isPresent",
            proto: "()Z",
            handler: is_present,
        },
        MethodSpec {
            name: "get",
            proto: "()Ljava/lang/Object;",
            handler: get,
        },
        MethodSpec {
            name: "orElse",
            proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
            handler: or_else,
        },
        MethodSpec {
            name: "ifPresent",
            proto: "(Ljava/util/function/Consumer;)V",
            handler: if_present,
        },
    ],
}];

fn value_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: OPTIONAL.to_owned(),
        type_descriptor: "Ljava/lang/Object;".to_owned(),
        name: "value".to_owned(),
    }
}

fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

fn stored_value(call: &FrameworkCall<'_>, optional: &DexValue) -> Option<DexValue> {
    call.read_field(optional, &value_field())
        .filter(|value| !is_null(value))
}

fn wrap(call: &FrameworkCall<'_>, value: Option<DexValue>) -> DexExecutionResult {
    let optional = call.alloc_object(OPTIONAL);
    if let Some(value) = value {
        call.write_field(&optional, &value_field(), value);
    }
    DexExecutionResult::Value(optional)
}

fn throw(
    call: &FrameworkCall<'_>,
    class_descriptor: &str,
    message: Option<&str>,
) -> DexExecutionResult {
    DexExecutionResult::Throw(
        call.vm()
            .allocate_generated_exception(DexGeneratedException {
                class_descriptor: class_descriptor.to_owned(),
                detail_message: message.map(str::to_owned),
            }),
    )
}

fn empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(wrap(call, None)))
}

// cite: libcore Optional.java#of
fn of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(value) = call.arg(0) else {
        return Ok(None);
    };
    if is_null(value) {
        return Ok(Some(throw(call, "Ljava/lang/NullPointerException;", None)));
    }
    Ok(Some(wrap(call, Some(value.clone()))))
}

// cite: libcore Optional.java#ofNullable
fn of_nullable(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(value) = call.arg(0) else {
        return Ok(None);
    };
    let value = (!is_null(value)).then(|| value.clone());
    Ok(Some(wrap(call, value)))
}

// cite: libcore Optional.java#isPresent
fn is_present(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(optional) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(i32::from(
        stored_value(call, optional).is_some(),
    ))))
}

// cite: libcore Optional.java#get
fn get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(optional) = call.arg(0) else {
        return Ok(None);
    };
    Ok(Some(match stored_value(call, optional) {
        Some(value) => DexExecutionResult::Value(value),
        None => throw(
            call,
            "Ljava/util/NoSuchElementException;",
            Some("No value present"),
        ),
    }))
}

// cite: libcore Optional.java#ifPresent
fn if_present(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(optional), Some(consumer)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(value) = stored_value(call, optional) else {
        return Ok(Some(DexExecutionResult::Void));
    };
    let consumer = consumer.clone();
    let proto = DexProto {
        shorty: "VL".to_owned(),
        return_type: "V".to_owned(),
        parameters: vec!["Ljava/lang/Object;".to_owned()],
    };
    invoke_guest_callback(call, &consumer, "accept", proto, &[consumer.clone(), value])
}

// cite: libcore Optional.java#orElse
fn or_else(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(optional), Some(other)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        stored_value(call, optional).unwrap_or_else(|| other.clone()),
    )))
}
