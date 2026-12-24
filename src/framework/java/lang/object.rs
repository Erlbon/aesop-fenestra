use crate::dex_interpreter::{DexExecutionResult, DexParkedExecution, DexValue};
use crate::error::Result;
use crate::framework::helpers::{abstract_method, descriptor_to_java_name, value_class_descriptor};
use crate::framework::java::lang::reflect_impl::class_reference;
use crate::framework::java::lang::{
    core_impl as java_core, primitives_impl as java_primitives, reflect_impl as reflection,
};
use crate::framework::java::net::errors::throw;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};

// cite: libcore Object.java#Object
// cite: libcore Cloneable.java#Cloneable
// cite: libcore AutoCloseable.java#AutoCloseable
// cite: libcore Appendable.java#Appendable
// cite: libcore Comparable.java#Comparable
// cite: libcore Runnable.java#Runnable
// cite: libcore CharSequence.java#CharSequence
// cite: libcore Enum.java#Enum
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Object;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: void_noop,
            },
            MethodSpec {
                name: "getClass",
                proto: "()Ljava/lang/Class;",
                handler: object_get_class,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: object_hash_code,
            },
            MethodSpec {
                name: "clone",
                proto: "()Ljava/lang/Object;",
                handler: object_clone,
            },
            // cite: libcore Object.java#wait
            MethodSpec {
                name: "wait",
                proto: "()V",
                handler: object_wait,
            },
            MethodSpec {
                name: "wait",
                proto: "(J)V",
                handler: object_wait_timeout,
            },
            MethodSpec {
                name: "wait",
                proto: "(JI)V",
                handler: object_wait_timeout_nanos,
            },
            // cite: libcore Object.java#notify
            MethodSpec {
                name: "notify",
                proto: "()V",
                handler: object_notify,
            },
            // cite: libcore Object.java#notifyAll
            MethodSpec {
                name: "notifyAll",
                proto: "()V",
                handler: object_notify_all,
            },
            // cite: libcore Object.java#finalize
            MethodSpec {
                name: "finalize",
                proto: "()V",
                handler: |_| Ok(Some(DexExecutionResult::Void)),
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: object_equals,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: object_to_string,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Cloneable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/AutoCloseable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Appendable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore Appendable.java#append; AbstractStringBuilder.java#append
        methods: &[
            MethodSpec {
                name: "append",
                proto: "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;",
                handler: super::string::sb_append_char_sequence,
            },
            MethodSpec {
                name: "append",
                proto: "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;",
                handler: super::string::sb_append_char_sequence_range,
            },
            MethodSpec {
                name: "append",
                proto: "(C)Ljava/lang/Appendable;",
                handler: super::string::sb_append_char,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Comparable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "compareTo",
            proto: "(Ljava/lang/Object;)I",
            handler: comparable_compare_to,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Runnable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: libcore Runnable.java#run
        methods: &[MethodSpec {
            name: "run",
            proto: "()V",
            handler: abstract_method,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/CharSequence;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: object_to_string,
            },
            MethodSpec {
                name: "subSequence",
                proto: "(II)Ljava/lang/CharSequence;",
                handler: char_sequence_sub_sequence,
            },
            MethodSpec {
                name: "length",
                proto: "()I",
                handler: char_sequence_length,
            },
            MethodSpec {
                name: "charAt",
                proto: "(I)C",
                handler: char_sequence_char_at,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Enum;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Comparable;", "Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;I)V",
                handler: enum_init,
            },
            MethodSpec {
                name: "valueOf",
                proto: "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
                handler: enum_value_of,
            },
            // cite: libcore Enum.java#getDeclaringClass
            MethodSpec {
                name: "getDeclaringClass",
                proto: "()Ljava/lang/Class;",
                handler: enum_get_declaring_class,
            },
            // cite: libcore Enum.java#compareTo, ordinal, name, toString
            MethodSpec {
                name: "compareTo",
                proto: "(Ljava/lang/Enum;)I",
                handler: enum_compare_to,
            },
            MethodSpec {
                name: "compareTo",
                proto: "(Ljava/lang/Object;)I",
                handler: enum_compare_to,
            },
            MethodSpec {
                name: "ordinal",
                proto: "()I",
                handler: enum_ordinal,
            },
            MethodSpec {
                name: "name",
                proto: "()Ljava/lang/String;",
                handler: enum_name,
            },
            MethodSpec {
                name: "toString",
                proto: "()Ljava/lang/String;",
                handler: enum_name,
            },
        ],
    },
];

fn void_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn object_get_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(reflection::object_get_class(invocation).map(DexExecutionResult::Value))
}

// cite: libcore Object.java#hashCode
fn object_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(
        invocation.kind,
        crate::dex_interpreter::DexInvokeKind::Virtual
            | crate::dex_interpreter::DexInvokeKind::Interface
    ) {
        if let Some(receiver) = invocation.arguments.first() {
            if let Some(class_descriptor) = call.value_class_descriptor(receiver) {
                if let Some((owner, _)) = crate::framework::FrameworkRegistry::global()
                    .resolve_method_owner(class_descriptor, "hashCode", "()I")
                {
                    if owner != "Ljava/lang/Object;" {
                        let method = crate::dex::DexMethodId {
                            class_descriptor: owner.to_owned(),
                            name: "hashCode".to_owned(),
                            proto: crate::dex::DexProto {
                                shorty: "I".to_owned(),
                                return_type: "I".to_owned(),
                                parameters: Vec::new(),
                            },
                        };
                        let invocation = invocation.clone();
                        let depth = call.depth() + 1;
                        if let Some(result) = call.vm().invoke_registered_framework_method(
                            &method,
                            Some(&invocation),
                            depth,
                            None,
                        )? {
                            return Ok(Some(result));
                        }
                    }
                }
            }
        }
    }
    Ok(reflection::object_hash_code(invocation).map(DexExecutionResult::Int))
}

// cite: art java_lang_Object.cc#Object_internalClone
// cite: libcore Object.java#clone
fn object_clone(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(invocation), Some(receiver)) = (call.invocation(), call.arg(0)) else {
        return Ok(None);
    };
    let Some(class) = value_class_descriptor(receiver).and_then(descriptor_to_java_name) else {
        return Ok(None);
    };
    if !call
        .vm()
        .value_matches_type(receiver, "Ljava/lang/Cloneable;")
    {
        let message = format!("Class {class} doesn't implement Cloneable");
        return Ok(Some(throw(
            call,
            "Ljava/lang/CloneNotSupportedException;",
            &message,
        )));
    }
    Ok(call
        .vm()
        .clone_object(invocation)
        .map(DexExecutionResult::Value))
}

fn is_main_guest_thread(thread: &DexValue) -> bool {
    matches!(
        thread,
        DexValue::Reference(reference) if reference.as_ref() == "Ljava/lang/Thread;:main"
    )
}

fn monitor_wait_key(call: &FrameworkCall<'_>, receiver: &DexValue) -> String {
    format!("monitor:{}", call.value_identity_key(receiver))
}

// cite: libcore Object.java#wait
fn object_wait(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let current = call.vm().current_guest_thread();
    if is_main_guest_thread(&current) {
        let _ = call.vm().pump_pending_threads(call.depth())?;
        return Ok(Some(DexExecutionResult::Void));
    }
    let key = monitor_wait_key(call, receiver);
    let mut collections = call.collections_mut();
    let waiters = collections.condition_waiters.entry(key).or_default();
    if !waiters.contains(&current) {
        waiters.push(current);
    }
    Ok(Some(
        DexExecutionResult::Parked(DexParkedExecution::empty()),
    ))
}

// cite: libcore Object.java#wait
fn object_wait_timeout(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, millis) = match args {
        [receiver, DexValue::Long(ms)] => (receiver, *ms),
        [receiver, DexValue::Long(lo), DexValue::Long(hi)] if lo == hi => (receiver, *lo),
        _ => return Ok(None),
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let current = call.vm().current_guest_thread();
    if is_main_guest_thread(&current) {
        let _ = call.vm().pump_pending_threads(call.depth())?;
        return Ok(Some(DexExecutionResult::Void));
    }
    let key = monitor_wait_key(call, receiver);
    let mut collections = call.collections_mut();
    let waiters = collections.condition_waiters.entry(key).or_default();
    if !waiters.contains(&current) {
        waiters.push(current);
    }
    let parked = if millis > 0 {
        DexParkedExecution::with_park_timeout(millis.saturating_mul(1_000_000))
    } else {
        DexParkedExecution::empty()
    };
    Ok(Some(DexExecutionResult::Parked(parked)))
}

// cite: libcore Object.java#wait
fn object_wait_timeout_nanos(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (receiver, millis, nanos) = match args {
        [receiver, DexValue::Long(ms), DexValue::Int(ns)] => (receiver, *ms, *ns),
        [receiver, DexValue::Long(lo), DexValue::Long(hi), DexValue::Int(ns)] if lo == hi => {
            (receiver, *lo, *ns)
        }
        _ => return Ok(None),
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let current = call.vm().current_guest_thread();
    if is_main_guest_thread(&current) {
        let _ = call.vm().pump_pending_threads(call.depth())?;
        return Ok(Some(DexExecutionResult::Void));
    }
    let key = monitor_wait_key(call, receiver);
    let mut collections = call.collections_mut();
    let waiters = collections.condition_waiters.entry(key).or_default();
    if !waiters.contains(&current) {
        waiters.push(current);
    }
    let total_nanos = millis
        .saturating_mul(1_000_000)
        .saturating_add(i64::from(nanos.max(0)));
    let parked = if total_nanos > 0 {
        DexParkedExecution::with_park_timeout(total_nanos)
    } else {
        DexParkedExecution::empty()
    };
    Ok(Some(DexExecutionResult::Parked(parked)))
}

// cite: libcore Object.java#notify
fn object_notify(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    let key = monitor_wait_key(call, receiver);
    let waiter = {
        let mut collections = call.collections_mut();
        collections
            .condition_waiters
            .get_mut(&key)
            .and_then(|list| {
                if list.is_empty() {
                    None
                } else {
                    Some(list.remove(0))
                }
            })
    };
    if let Some(thread) = waiter {
        let _ = call.vm().unpark_thread(&thread);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn object_notify_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if java_core::object_notify_all(invocation).is_none() {
        return Ok(None);
    }
    if let Some(receiver) = invocation.arguments.first() {
        let key = monitor_wait_key(call, receiver);
        let waiters = call
            .collections_mut()
            .condition_waiters
            .remove(&key)
            .unwrap_or_default();
        for thread in waiters {
            let _ = call.vm().unpark_thread(&thread);
        }
    }
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore Object.java#equals
fn object_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(
        invocation.kind,
        crate::dex_interpreter::DexInvokeKind::Virtual
            | crate::dex_interpreter::DexInvokeKind::Interface
    ) {
        if let Some(receiver) = invocation.arguments.first() {
            if let Some(class_descriptor) = call.value_class_descriptor(receiver) {
                if let Some((owner, _)) = crate::framework::FrameworkRegistry::global()
                    .resolve_method_owner(class_descriptor, "equals", "(Ljava/lang/Object;)Z")
                {
                    if owner != "Ljava/lang/Object;" {
                        let method = crate::dex::DexMethodId {
                            class_descriptor: owner.to_owned(),
                            name: "equals".to_owned(),
                            proto: crate::dex::DexProto {
                                shorty: "ZL".to_owned(),
                                return_type: "Z".to_owned(),
                                parameters: vec!["Ljava/lang/Object;".to_owned()],
                            },
                        };
                        let invocation = invocation.clone();
                        let depth = call.depth() + 1;
                        if let Some(result) = call.vm().invoke_registered_framework_method(
                            &method,
                            Some(&invocation),
                            depth,
                            None,
                        )? {
                            return Ok(Some(result));
                        }
                    }
                }
            }
        }
    }
    Ok(java_primitives::object_equals(invocation).map(DexExecutionResult::Int))
}

fn object_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .object_to_string(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}

fn comparable_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .comparable_compare_to(invocation)
        .map(DexExecutionResult::Int))
}

fn char_sequence_sub_sequence(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .char_sequence_sub_sequence(invocation)
        .map(DexExecutionResult::Value))
}

fn char_sequence_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore CharSequence.java#length
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(receiver) = invocation.arguments.first() else {
        return Ok(None);
    };
    let Some(text) = call.vm().char_sequence_text(receiver) else {
        return Ok(None);
    };
    Ok(i32::try_from(text.encode_utf16().count())
        .ok()
        .map(DexExecutionResult::Int))
}

pub(super) fn char_sequence_char_at(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    // cite: libcore CharSequence.java#charAt
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(receiver) = invocation.arguments.first() else {
        return Ok(None);
    };
    let Some(text) = call.vm().char_sequence_text(receiver) else {
        return Ok(None);
    };
    let Some(DexValue::Int(index)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    let Ok(index) = usize::try_from(*index) else {
        return Ok(None);
    };
    Ok(text
        .encode_utf16()
        .nth(index)
        .map(|unit| DexExecutionResult::Int(i32::from(unit))))
}

fn enum_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().initialize_enum(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn enum_value_of(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().enum_value_of(invocation))
}

// cite: libcore Enum.java#getDeclaringClass
fn enum_get_declaring_class(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(class) = call
        .arg(0)
        .and_then(|constant| call.value_class_descriptor(constant))
    else {
        return Ok(None);
    };
    let declaring = call
        .vm()
        .superclass_descriptor(class)
        .filter(|superclass| superclass != "Ljava/lang/Enum;")
        .unwrap_or_else(|| class.to_owned());
    Ok(Some(DexExecutionResult::Value(class_reference(&declaring))))
}

fn enum_compare_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .enum_compare_to(&invocation.arguments)
        .map(DexExecutionResult::Int))
}

fn enum_ordinal(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .enum_ordinal(invocation)
        .map(DexExecutionResult::Int))
}

fn enum_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .enum_name(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(std::rc::Rc::from(value)))))
}
