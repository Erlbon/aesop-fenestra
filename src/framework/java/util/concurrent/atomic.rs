use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_PUBLIC,
};

// cite: libcore AtomicBoolean.java#AtomicBoolean
// cite: libcore AtomicInteger.java#AtomicInteger
// cite: libcore AtomicLong.java#AtomicLong
// cite: libcore AtomicIntegerArray.java#AtomicIntegerArray
// cite: libcore AtomicLongArray.java#AtomicLongArray
// cite: libcore AtomicReference.java#AtomicReference
// cite: libcore AtomicReferenceArray.java#AtomicReferenceArray
// cite: libcore AtomicReferenceFieldUpdater.java#AtomicReferenceFieldUpdater
// cite: libcore AtomicIntegerFieldUpdater.java#AtomicIntegerFieldUpdater
// cite: libcore AtomicLongFieldUpdater.java#AtomicLongFieldUpdater
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicBoolean;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicBoolean.java#AtomicBoolean, get, set, lazySet, getAndSet, compareAndSet, weakCompareAndSet
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: ab_init_zero,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Z)V",
                handler: ab_init_val,
            },
            MethodSpec {
                name: "get",
                proto: "()Z",
                handler: ab_get,
            },
            MethodSpec {
                name: "set",
                proto: "(Z)V",
                handler: ab_set,
            },
            MethodSpec {
                name: "lazySet",
                proto: "(Z)V",
                handler: ab_set,
            },
            MethodSpec {
                name: "getAndSet",
                proto: "(Z)Z",
                handler: ab_get_and_set,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(ZZ)Z",
                handler: ab_cas,
            },
            MethodSpec {
                name: "weakCompareAndSet",
                proto: "(ZZ)Z",
                handler: ab_cas,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicInteger;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicInteger.java#AtomicInteger, incrementAndGet, getAndIncrement, decrementAndGet, get, set, lazySet, addAndGet, getAndAdd, compareAndSet, weakCompareAndSet
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: ai_init_zero,
            },
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: ai_init_val,
            },
            MethodSpec {
                name: "incrementAndGet",
                proto: "()I",
                handler: ai_inc_and_get,
            },
            MethodSpec {
                name: "getAndIncrement",
                proto: "()I",
                handler: ai_get_and_inc,
            },
            MethodSpec {
                name: "decrementAndGet",
                proto: "()I",
                handler: ai_dec_and_get,
            },
            MethodSpec {
                name: "get",
                proto: "()I",
                handler: ai_get,
            },
            MethodSpec {
                name: "set",
                proto: "(I)V",
                handler: ai_set,
            },
            MethodSpec {
                name: "lazySet",
                proto: "(I)V",
                handler: ai_set,
            },
            MethodSpec {
                name: "addAndGet",
                proto: "(I)I",
                handler: ai_add_and_get,
            },
            MethodSpec {
                name: "getAndAdd",
                proto: "(I)I",
                handler: ai_get_and_add,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(II)Z",
                handler: ai_cas,
            },
            MethodSpec {
                name: "weakCompareAndSet",
                proto: "(II)Z",
                handler: ai_cas,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicLong;",
        superclass: Some("Ljava/lang/Number;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicLong.java#AtomicLong, get, set, lazySet, getAndSet, compareAndSet, weakCompareAndSet, getAndIncrement, getAndDecrement, getAndAdd, incrementAndGet, decrementAndGet, addAndGet
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: al_init_zero,
            },
            MethodSpec {
                name: "<init>",
                proto: "(J)V",
                handler: al_init_val,
            },
            MethodSpec {
                name: "get",
                proto: "()J",
                handler: al_get,
            },
            MethodSpec {
                name: "set",
                proto: "(J)V",
                handler: al_set,
            },
            MethodSpec {
                name: "lazySet",
                proto: "(J)V",
                handler: al_set,
            },
            MethodSpec {
                name: "getAndSet",
                proto: "(J)J",
                handler: al_get_and_set,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(JJ)Z",
                handler: al_cas,
            },
            MethodSpec {
                name: "weakCompareAndSet",
                proto: "(JJ)Z",
                handler: al_cas,
            },
            MethodSpec {
                name: "getAndIncrement",
                proto: "()J",
                handler: al_get_and_inc,
            },
            MethodSpec {
                name: "getAndDecrement",
                proto: "()J",
                handler: al_get_and_dec,
            },
            MethodSpec {
                name: "getAndAdd",
                proto: "(J)J",
                handler: al_get_and_add,
            },
            MethodSpec {
                name: "incrementAndGet",
                proto: "()J",
                handler: al_inc_and_get,
            },
            MethodSpec {
                name: "decrementAndGet",
                proto: "()J",
                handler: al_dec_and_get,
            },
            MethodSpec {
                name: "addAndGet",
                proto: "(J)J",
                handler: al_add_and_get,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicLongArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicReference;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicReference.java#AtomicReference, get, set, getAndSet, compareAndSet
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: ar_init_empty,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Object;)V",
                handler: ar_init,
            },
            MethodSpec {
                name: "get",
                proto: "()Ljava/lang/Object;",
                handler: ar_get,
            },
            MethodSpec {
                name: "set",
                proto: "(Ljava/lang/Object;)V",
                handler: ar_set,
            },
            MethodSpec {
                name: "getAndSet",
                proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
                handler: ar_get_and_set,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                handler: ar_cas,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceArray;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicReferenceArray.java#AtomicReferenceArray, length, get, set, lazySet, getAndSet, compareAndSet
            MethodSpec {
                name: "<init>",
                proto: "(I)V",
                handler: ara_init,
            },
            MethodSpec {
                name: "length",
                proto: "()I",
                handler: ara_length,
            },
            MethodSpec {
                name: "get",
                proto: "(I)Ljava/lang/Object;",
                handler: ara_get,
            },
            MethodSpec {
                name: "set",
                proto: "(ILjava/lang/Object;)V",
                handler: ara_set,
            },
            MethodSpec {
                name: "lazySet",
                proto: "(ILjava/lang/Object;)V",
                handler: ara_set,
            },
            MethodSpec {
                name: "getAndSet",
                proto: "(ILjava/lang/Object;)Ljava/lang/Object;",
                handler: ara_get_and_set,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(ILjava/lang/Object;Ljava/lang/Object;)Z",
                handler: ara_cas,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicReferenceFieldUpdater.java#newUpdater, get, set, lazySet, getAndSet, compareAndSet, weakCompareAndSet
            MethodSpec {
                name: "newUpdater",
                proto: "(Ljava/lang/Class;Ljava/lang/Class;Ljava/lang/String;)Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;",
                handler: arfu_new,
            },
            MethodSpec {
                name: "get",
                proto: "(Ljava/lang/Object;)Ljava/lang/Object;",
                handler: arfu_get,
            },
            MethodSpec {
                name: "set",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;)V",
                handler: arfu_set,
            },
            MethodSpec {
                name: "lazySet",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;)V",
                handler: arfu_set,
            },
            MethodSpec {
                name: "getAndSet",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                handler: arfu_get_and_set,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z",
                handler: arfu_cas,
            },
            MethodSpec {
                name: "weakCompareAndSet",
                proto: "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z",
                handler: arfu_cas,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicIntegerFieldUpdater.java#newUpdater, get, set, lazySet, compareAndSet, weakCompareAndSet, incrementAndGet, getAndIncrement, getAndDecrement, addAndGet, decrementAndGet
            MethodSpec {
                name: "newUpdater",
                proto: "(Ljava/lang/Class;Ljava/lang/String;)Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;",
                handler: aifu_new,
            },
            MethodSpec {
                name: "get",
                proto: "(Ljava/lang/Object;)I",
                handler: aifu_get,
            },
            MethodSpec {
                name: "set",
                proto: "(Ljava/lang/Object;I)V",
                handler: aifu_set,
            },
            MethodSpec {
                name: "lazySet",
                proto: "(Ljava/lang/Object;I)V",
                handler: aifu_set,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(Ljava/lang/Object;II)Z",
                handler: aifu_cas,
            },
            MethodSpec {
                name: "weakCompareAndSet",
                proto: "(Ljava/lang/Object;II)Z",
                handler: aifu_cas,
            },
            MethodSpec {
                name: "incrementAndGet",
                proto: "(Ljava/lang/Object;)I",
                handler: aifu_inc_and_get,
            },
            MethodSpec {
                name: "getAndIncrement",
                proto: "(Ljava/lang/Object;)I",
                handler: aifu_get_and_inc,
            },
            MethodSpec {
                name: "getAndDecrement",
                proto: "(Ljava/lang/Object;)I",
                handler: aifu_get_and_dec,
            },
            MethodSpec {
                name: "addAndGet",
                proto: "(Ljava/lang/Object;I)I",
                handler: aifu_add_and_get,
            },
            MethodSpec {
                name: "decrementAndGet",
                proto: "(Ljava/lang/Object;)I",
                handler: aifu_dec_and_get,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicLongFieldUpdater.java#newUpdater, get, getAndIncrement, incrementAndGet, getAndDecrement, decrementAndGet, addAndGet, set, lazySet, compareAndSet, weakCompareAndSet
            MethodSpec {
                name: "newUpdater",
                proto: "(Ljava/lang/Class;Ljava/lang/String;)Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;",
                handler: alfu_new,
            },
            MethodSpec {
                name: "get",
                proto: "(Ljava/lang/Object;)J",
                handler: alfu_get,
            },
            MethodSpec {
                name: "getAndIncrement",
                proto: "(Ljava/lang/Object;)J",
                handler: alfu_get_and_inc,
            },
            MethodSpec {
                name: "incrementAndGet",
                proto: "(Ljava/lang/Object;)J",
                handler: alfu_inc_and_get,
            },
            MethodSpec {
                name: "getAndDecrement",
                proto: "(Ljava/lang/Object;)J",
                handler: alfu_get_and_dec,
            },
            MethodSpec {
                name: "decrementAndGet",
                proto: "(Ljava/lang/Object;)J",
                handler: alfu_dec_and_get,
            },
            MethodSpec {
                name: "addAndGet",
                proto: "(Ljava/lang/Object;J)J",
                handler: alfu_add_and_get,
            },
            MethodSpec {
                name: "set",
                proto: "(Ljava/lang/Object;J)V",
                handler: alfu_set,
            },
            MethodSpec {
                name: "lazySet",
                proto: "(Ljava/lang/Object;J)V",
                handler: alfu_set,
            },
            MethodSpec {
                name: "compareAndSet",
                proto: "(Ljava/lang/Object;JJ)Z",
                handler: alfu_cas,
            },
            MethodSpec {
                name: "weakCompareAndSet",
                proto: "(Ljava/lang/Object;JJ)Z",
                handler: alfu_cas,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: MARKABLE_REFERENCE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore AtomicMarkableReference.java#AtomicMarkableReference, getReference, isMarked, set
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Object;Z)V",
                handler: markable_set,
            },
            MethodSpec {
                name: "set",
                proto: "(Ljava/lang/Object;Z)V",
                handler: markable_set,
            },
            MethodSpec {
                name: "getReference",
                proto: "()Ljava/lang/Object;",
                handler: markable_get_reference,
            },
            MethodSpec {
                name: "isMarked",
                proto: "()Z",
                handler: markable_is_marked,
            },
        ],
    },
];

fn class_ref_descriptor(value: &DexValue) -> Option<&str> {
    let DexValue::Reference(reference) = value else {
        return None;
    };
    reference.strip_prefix("Ljava/lang/Class;:")
}

fn ab_init_zero(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_atomic_boolean(invocation, 0)
        .map(|()| DexExecutionResult::Void))
}

fn ab_init_val(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::Int(initial_value)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_atomic_boolean(invocation, *initial_value)
        .map(|()| DexExecutionResult::Void))
}

fn ab_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_boolean_get(invocation)
        .map(DexExecutionResult::Int))
}

fn ab_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_boolean_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn ab_get_and_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_boolean_get_and_set(invocation)
        .map(DexExecutionResult::Int))
}

fn ab_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_boolean_compare_and_set(invocation)
        .map(DexExecutionResult::Int))
}

fn atomic_long_value_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/util/concurrent/atomic/AtomicLong;".to_owned(),
        type_descriptor: "J".to_owned(),
        name: "value".to_owned(),
    }
}

fn al_read(call: &FrameworkCall<'_>, receiver: &DexValue) -> i64 {
    match call.read_field(receiver, &atomic_long_value_field()) {
        Some(DexValue::Long(value)) => value,
        _ => 0,
    }
}

fn al_init_zero(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    let receiver = receiver.clone();
    if !call.value_is_object_like(&receiver) {
        return Ok(None);
    }
    Ok(call
        .write_field(&receiver, &atomic_long_value_field(), DexValue::Long(0))
        .then_some(DexExecutionResult::Void))
}

fn al_long_arg(args: &[DexValue], index: usize) -> Option<i64> {
    match (args.get(index), args.get(index + 1)) {
        (Some(DexValue::Long(low)), Some(DexValue::Long(high))) if low == high => Some(*low),
        (Some(DexValue::Long(value)), None) => Some(*value),
        _ => None,
    }
}

fn al_init_val(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 2 | 3) {
        return Ok(None);
    }
    let receiver = args[0].clone();
    let Some(initial) = al_long_arg(args, 1) else {
        return Ok(None);
    };
    if !call.value_is_object_like(&receiver) {
        return Ok(None);
    }
    Ok(call
        .write_field(
            &receiver,
            &atomic_long_value_field(),
            DexValue::Long(initial),
        )
        .then_some(DexExecutionResult::Void))
}

fn al_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    if !call.value_is_object_like(receiver) {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Value(DexValue::Long(al_read(
        call, receiver,
    )))))
}

fn al_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 2 | 3) {
        return Ok(None);
    }
    let receiver = args[0].clone();
    let Some(value) = al_long_arg(args, 1) else {
        return Ok(None);
    };
    if !call.value_is_object_like(&receiver) {
        return Ok(None);
    }
    Ok(call
        .write_field(&receiver, &atomic_long_value_field(), DexValue::Long(value))
        .then_some(DexExecutionResult::Void))
}

fn al_get_and_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 2 | 3) {
        return Ok(None);
    }
    let receiver = args[0].clone();
    let Some(next) = al_long_arg(args, 1) else {
        return Ok(None);
    };
    if !call.value_is_object_like(&receiver) {
        return Ok(None);
    }
    let prev = al_read(call, &receiver);
    Ok(call
        .write_field(&receiver, &atomic_long_value_field(), DexValue::Long(next))
        .then_some(DexExecutionResult::Value(DexValue::Long(prev))))
}

fn al_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    let (expect, update) = match args {
        [_, DexValue::Long(e0), DexValue::Long(e1), DexValue::Long(u0), DexValue::Long(u1)]
            if e0 == e1 && u0 == u1 =>
        {
            (*e0, *u0)
        }
        [_, DexValue::Long(e), DexValue::Long(u)] => (*e, *u),
        _ => return Ok(None),
    };
    let receiver = args[0].clone();
    if !call.value_is_object_like(&receiver) {
        return Ok(None);
    }
    let current = al_read(call, &receiver);
    if current != expect {
        return Ok(Some(DexExecutionResult::Int(0)));
    }
    Ok(call
        .write_field(
            &receiver,
            &atomic_long_value_field(),
            DexValue::Long(update),
        )
        .then_some(DexExecutionResult::Int(1)))
}

fn al_get_and_inc(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    al_delta(call, 1, false)
}

fn al_get_and_dec(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    al_delta(call, -1, false)
}

fn al_inc_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    al_delta(call, 1, true)
}

fn al_dec_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    al_delta(call, -1, true)
}

fn al_get_and_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 2 | 3) {
        return Ok(None);
    }
    let Some(delta) = al_long_arg(args, 1) else {
        return Ok(None);
    };
    al_delta(call, delta, false)
}

fn al_add_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if !matches!(args.len(), 2 | 3) {
        return Ok(None);
    }
    let Some(delta) = al_long_arg(args, 1) else {
        return Ok(None);
    };
    al_delta(call, delta, true)
}

fn al_delta(
    call: &mut FrameworkCall<'_>,
    delta: i64,
    return_updated: bool,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if !call.value_is_object_like(&receiver) {
        return Ok(None);
    }
    let prev = al_read(call, &receiver);
    let next = prev.wrapping_add(delta);
    let result = if return_updated { next } else { prev };
    Ok(call
        .write_field(&receiver, &atomic_long_value_field(), DexValue::Long(next))
        .then_some(DexExecutionResult::Value(DexValue::Long(result))))
}

fn ai_init_zero(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_atomic_integer(invocation, 0)
        .map(|()| DexExecutionResult::Void))
}

fn ai_init_val(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(DexValue::Int(initial_value)) = invocation.arguments.get(1) else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_atomic_integer(invocation, *initial_value)
        .map(|()| DexExecutionResult::Void))
}

fn ai_inc_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .increment_atomic_integer(invocation)
        .map(DexExecutionResult::Int))
}

fn ai_get_and_inc(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .get_and_increment_atomic_integer(invocation)
        .map(DexExecutionResult::Int))
}

fn ai_dec_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .decrement_atomic_integer(invocation)
        .map(DexExecutionResult::Int))
}

fn ai_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_get(invocation)
        .map(DexExecutionResult::Int))
}

fn ai_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn ai_add_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_add(invocation)
        .map(|(_, current)| DexExecutionResult::Int(current)))
}

fn ai_get_and_add(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_add(invocation)
        .map(|(previous, _)| DexExecutionResult::Int(previous)))
}

fn ai_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_compare_and_set(invocation)
        .map(DexExecutionResult::Int))
}

fn ar_init_empty(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_empty_atomic_reference(invocation)
        .map(|()| DexExecutionResult::Void))
}

const MARKABLE_REFERENCE: &str = "Ljava/util/concurrent/atomic/AtomicMarkableReference;";

fn markable_field(name: &str, type_descriptor: &str) -> DexFieldId {
    DexFieldId {
        class_descriptor: MARKABLE_REFERENCE.to_owned(),
        type_descriptor: type_descriptor.to_owned(),
        name: name.to_owned(),
    }
}

// cite: libcore AtomicMarkableReference.java#AtomicMarkableReference, set
fn markable_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, reference, mark]) = call.args() else {
        return Ok(None);
    };
    call.write_field(
        receiver,
        &markable_field("reference", "Ljava/lang/Object;"),
        reference.clone(),
    );
    call.write_field(receiver, &markable_field("mark", "Z"), mark.clone());
    Ok(Some(DexExecutionResult::Void))
}

// cite: libcore AtomicMarkableReference.java#getReference
fn markable_get_reference(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &markable_field("reference", "Ljava/lang/Object;"))
        .map(DexExecutionResult::Value))
}

// cite: libcore AtomicMarkableReference.java#isMarked
fn markable_is_marked(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(DexValue::Int(mark)) = call.read_field(receiver, &markable_field("mark", "Z")) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Int(mark)))
}

fn ar_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_atomic_reference(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn ar_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_get(invocation)
        .map(DexExecutionResult::Value))
}

fn ar_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn ar_get_and_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_get_and_set(invocation)
        .map(DexExecutionResult::Value))
}

fn ar_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_compare_and_set(invocation)
        .map(DexExecutionResult::Int))
}

fn ara_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_atomic_reference_array(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn ara_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_array_length(invocation)
        .map(DexExecutionResult::Int))
}

fn ara_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_array_get(invocation)
        .map(DexExecutionResult::Value))
}

fn ara_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_array_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn ara_get_and_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_array_get_and_set(invocation)
        .map(DexExecutionResult::Value))
}

fn ara_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_array_compare_and_set(invocation)
        .map(DexExecutionResult::Int))
}

fn arfu_new(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 3 {
        return Ok(None);
    }
    let Some(target) = class_ref_descriptor(&args[0]) else {
        return Ok(None);
    };
    let Some(value) = class_ref_descriptor(&args[1]) else {
        return Ok(None);
    };
    let DexValue::String(field_name) = &args[2] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Ljava/util/concurrent/atomic/AtomicReferenceFieldUpdater;:{target}:{value}:{field_name}"
        )),
    ))))
}

fn arfu_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_field_updater_get(invocation)
        .map(DexExecutionResult::Value))
}

fn arfu_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_field_updater_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn arfu_get_and_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_field_updater_get_and_set(invocation)
        .map(DexExecutionResult::Value))
}

fn arfu_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_reference_field_updater_compare_and_set(invocation)
        .map(DexExecutionResult::Int))
}

fn aifu_new(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(target) = class_ref_descriptor(&args[0]) else {
        return Ok(None);
    };
    let DexValue::String(field_name) = &args[1] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Ljava/util/concurrent/atomic/AtomicIntegerFieldUpdater;:{target}:{field_name}"
        )),
    ))))
}

fn aifu_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_get(invocation)
        .map(DexExecutionResult::Int))
}

fn aifu_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn aifu_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_compare_and_set(invocation)
        .map(DexExecutionResult::Int))
}

fn aifu_inc_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_increment_and_get(invocation)
        .map(DexExecutionResult::Int))
}

fn aifu_get_and_inc(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_get_and_increment(invocation)
        .map(DexExecutionResult::Int))
}

fn aifu_get_and_dec(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_get_and_decrement(invocation)
        .map(DexExecutionResult::Int))
}

fn aifu_add_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_add_and_get(invocation)
        .map(DexExecutionResult::Int))
}

fn aifu_dec_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_integer_field_updater_decrement_and_get(invocation)
        .map(DexExecutionResult::Int))
}

fn alfu_new(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(args) = call.args() else {
        return Ok(None);
    };
    if args.len() != 2 {
        return Ok(None);
    }
    let Some(target) = class_ref_descriptor(&args[0]) else {
        return Ok(None);
    };
    let DexValue::String(field_name) = &args[1] else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(DexValue::Reference(
        Rc::from(format!(
            "Ljava/util/concurrent/atomic/AtomicLongFieldUpdater;:{target}:{field_name}"
        )),
    ))))
}

fn alfu_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_get(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn alfu_get_and_inc(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_get_and_increment(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn alfu_inc_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_increment_and_get(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn alfu_get_and_dec(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_get_and_decrement(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn alfu_dec_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_decrement_and_get(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn alfu_add_and_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_add_and_get(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn alfu_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_set(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn alfu_cas(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .atomic_long_field_updater_compare_and_set(invocation)
        .map(DexExecutionResult::Int))
}
