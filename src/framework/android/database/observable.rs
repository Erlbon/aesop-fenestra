use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java_calls::export;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    ACC_ABSTRACT, ACC_PUBLIC,
};

const OBJECT: &str = "Ljava/lang/Object;";

// cite: frameworks-base Observable.java#Observable, mObservers, registerObserver, unregisterObserver, unregisterAll
// cite: frameworks-base ContentObserver.java#ContentObserver
// cite: frameworks-base DataSetObserver.java#DataSetObserver, onChanged, onInvalidated
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/database/Observable;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[InstanceFieldSpec {
            name: "mObservers",
            type_descriptor: "Ljava/util/ArrayList;",
            default: default_null_field,
            writable: true,
        }],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: observable_init,
            },
            MethodSpec {
                name: "registerObserver",
                proto: "(Ljava/lang/Object;)V",
                handler: observable_register_observer,
            },
            MethodSpec {
                name: "unregisterObserver",
                proto: "(Ljava/lang/Object;)V",
                handler: observable_unregister_observer,
            },
            MethodSpec {
                name: "unregisterAll",
                proto: "()V",
                handler: observable_unregister_all,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/ContentObserver;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "(Landroid/os/Handler;)V",
            handler: content_observer_init,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/DataSetObserver;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onChanged",
                proto: "()V",
                handler: noop_void,
            },
            MethodSpec {
                name: "onInvalidated",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
];

fn observers_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/Observable;".to_owned(),
        name: "mObservers".to_owned(),
        type_descriptor: "Ljava/util/ArrayList;".to_owned(),
    }
}

fn ensure_observers_list(call: &mut FrameworkCall<'_>, receiver: &DexValue) -> Result<DexValue> {
    let base_field = observers_field();
    if let Some(existing) = call.read_field(receiver, &base_field) {
        if !matches!(existing, DexValue::Null) {
            return Ok(existing);
        }
    }
    let list = call.vm().new_array_list(Vec::new(), call.depth())?;
    call.write_field(receiver, &base_field, list.clone());
    Ok(list)
}

fn default_null_field(_ctx: &FrameworkFieldContext<'_>, _receiver: &DexValue) -> Option<DexValue> {
    Some(DexValue::Null)
}

// cite: frameworks-base Observable.java#Observable, mObservers
fn observable_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    ensure_observers_list(call, &receiver)?;
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Observable.java#registerObserver
fn observable_register_observer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, observer]) = call.args() else {
        return Ok(None);
    };
    if matches!(observer, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let receiver = receiver.clone();
    let observer = observer.clone();
    let list = ensure_observers_list(call, &receiver)?;
    let depth = call.depth();
    let contains = export!(call.vm().try_java_method(
        &list,
        "contains",
        &[OBJECT],
        "Z",
        &[observer.clone()],
        depth
    ));
    if matches!(contains, DexValue::Int(value) if value != 0) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    export!(call
        .vm()
        .try_java_method(&list, "add", &[OBJECT], "Z", &[observer], depth));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Observable.java#unregisterObserver
fn observable_unregister_observer(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([receiver, observer]) = call.args() else {
        return Ok(None);
    };
    if matches!(observer, DexValue::Null | DexValue::Int(0)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    let receiver = receiver.clone();
    let observer = observer.clone();
    let list = ensure_observers_list(call, &receiver)?;
    let depth = call.depth();
    let index =
        export!(call
            .vm()
            .try_java_method(&list, "indexOf", &[OBJECT], "I", &[observer], depth));
    if matches!(index, DexValue::Int(-1)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalStateException;"),
        )));
    }
    export!(call
        .vm()
        .try_java_method(&list, "remove", &["I"], OBJECT, &[index], depth));
    Ok(Some(DexExecutionResult::Void))
}

// cite: frameworks-base Observable.java#unregisterAll
fn observable_unregister_all(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let list = ensure_observers_list(call, &receiver)?;
    export!(call
        .vm()
        .try_java_method(&list, "clear", &[], "V", &[], call.depth()));
    Ok(Some(DexExecutionResult::Void))
}

fn noop_void(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn content_observer_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_initialize_content_observer(invocation)
        .map(|()| DexExecutionResult::Void))
}
