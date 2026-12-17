use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_INTERFACE, ACC_PUBLIC,
};

// cite: libcore ThreadLocal.java#ThreadLocal
// cite: libcore Iterable.java#Iterable
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/lang/ThreadLocal;",
        superclass: Some("Ljava/lang/Object;"),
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
                name: "get",
                proto: "()Ljava/lang/Object;",
                handler: thread_local_get,
            },
            MethodSpec {
                name: "initialValue",
                proto: "()Ljava/lang/Object;",
                handler: thread_local_initial_value,
            },
            MethodSpec {
                name: "set",
                proto: "(Ljava/lang/Object;)V",
                handler: thread_local_set,
            },
            MethodSpec {
                name: "remove",
                proto: "()V",
                handler: thread_local_remove,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/InheritableThreadLocal;",
        superclass: Some("Ljava/lang/ThreadLocal;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: void_noop,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/lang/Iterable;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "iterator",
            proto: "()Ljava/util/Iterator;",
            handler: iterable_iterator,
        }],
    },
];

fn void_noop(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn thread_local_initial_value(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore ThreadLocal.java#initialValue
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn thread_local_get(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore ThreadLocal.java#get, setInitialValue
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if let Some(value) = call.vm().read_stored_thread_local_value(invocation) {
        return Ok(Some(DexExecutionResult::Value(value)));
    }
    // Unset: run the (possibly overridden) initialValue() and remember its result.
    let receiver = match invocation.arguments.as_slice() {
        [receiver @ (DexValue::Object(_) | DexValue::Reference(_))] => receiver.clone(),
        _ => return Ok(None),
    };
    let initial = call.vm().dispatch_object_value_method(
        &receiver,
        "initialValue",
        crate::dex::DexProto {
            shorty: "L".to_owned(),
            return_type: "Ljava/lang/Object;".to_owned(),
            parameters: Vec::new(),
        },
        Vec::new(),
        "ThreadLocal.initialValue",
        call.depth() + 1,
    )?;
    let set_invocation = crate::dex_interpreter::DexInvocation {
        kind: crate::dex_interpreter::DexInvokeKind::Virtual,
        method_index: 0,
        range: false,
        argument_registers: smallvec::SmallVec::new(),
        arguments: smallvec::SmallVec::from_vec(vec![receiver, initial.clone()]),
    };
    let _ = call.vm().write_thread_local_value(&set_invocation);
    Ok(Some(DexExecutionResult::Value(initial)))
}

fn thread_local_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore ThreadLocal.java#set
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().write_thread_local_value(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn thread_local_remove(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore ThreadLocal.java#remove
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if call.vm().remove_thread_local_value(invocation).is_none() {
        return Ok(None);
    }
    Ok(Some(DexExecutionResult::Void))
}

fn iterable_iterator(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    // cite: libcore AbstractList.java#iterator, Itr
    let Some(invocation) = call.invocation() else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Reference(
            std::rc::Rc::from("Ljava/util/Iterator;.empty"),
        ))));
    };
    Ok(call
        .vm()
        .collection_iterator(&invocation.arguments[0])
        .or_else(|| call.vm().abstract_list_snapshot_iterator(invocation))
        .map(DexExecutionResult::Value))
}
