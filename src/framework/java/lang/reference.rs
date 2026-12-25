use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

// cite: libcore Reference.java#Reference
// cite: libcore WeakReference.java#WeakReference
// cite: libcore ReferenceQueue.java#ReferenceQueue
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ref/Reference;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore Reference.java#reachabilityFence
            MethodSpec {
                name: "reachabilityFence",
                proto: "(Ljava/lang/Object;)V",
                handler: noop_void,
            },
            // cite: libcore Reference.java#refersTo
            MethodSpec {
                name: "refersTo",
                proto: "(Ljava/lang/Object;)Z",
                handler: reference_refers_to,
            },
            // cite: libcore Reference.java#get, clear
            MethodSpec {
                name: "get",
                proto: "()Ljava/lang/Object;",
                handler: reference_get,
            },
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: reference_clear,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ref/WeakReference;",
        superclass: Some("Ljava/lang/ref/Reference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore WeakReference.java#WeakReference
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Object;)V",
                handler: weak_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Object;Ljava/lang/ref/ReferenceQueue;)V",
                handler: weak_init_with_queue,
            },
            MethodSpec {
                name: "get",
                proto: "()Ljava/lang/Object;",
                handler: reference_get,
            },
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: reference_clear,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ref/SoftReference;",
        superclass: Some("Ljava/lang/ref/Reference;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore SoftReference.java#SoftReference
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Object;)V",
                handler: weak_init,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/Object;Ljava/lang/ref/ReferenceQueue;)V",
                handler: weak_init_with_queue,
            },
            MethodSpec {
                name: "get",
                proto: "()Ljava/lang/Object;",
                handler: reference_get,
            },
            MethodSpec {
                name: "clear",
                proto: "()V",
                handler: reference_clear,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ref/ReferenceQueue;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: libcore ReferenceQueue.java#ReferenceQueue, poll
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "poll",
                proto: "()Ljava/lang/ref/Reference;",
                handler: return_null,
            },
        ],
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn return_null(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn weak_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_weak_reference(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn weak_init_with_queue(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_weak_reference_with_queue(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn reference_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(call
        .vm()
        .weak_reference_get(call.invocation())
        .map(DexExecutionResult::Value))
}

fn reference_refers_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([reference, object]) = call.args() else {
        return Ok(None);
    };
    let collections = call.vm().framework().collections.borrow();
    let refers = match collections.weak_reference_values.get_value(reference) {
        None | Some(DexValue::Null | DexValue::Int(0)) => {
            matches!(object, DexValue::Null | DexValue::Int(0))
        }
        Some(referent) => referent == object,
    };
    Ok(Some(DexExecutionResult::Int(i32::from(refers))))
}

fn reference_clear(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .weak_reference_clear(invocation)
        .map(|()| DexExecutionResult::Void))
}
