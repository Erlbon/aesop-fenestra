use std::rc::Rc;

use crate::dex::{DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::state::BinderState;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

pub(super) const INTERFACE_TRANSACTION: i32 = i32::from_be_bytes(*b"_NTF");
const DUMP_TRANSACTION: i32 = i32::from_be_bytes(*b"_DMP");
const SHELL_COMMAND_TRANSACTION: i32 = i32::from_be_bytes(*b"_CMD");

// cite: frameworks-base IBinder.java#IBinder
// cite: frameworks-base IInterface.java#IInterface
// cite: frameworks-base Binder.java#Binder
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/os/IBinder;",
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
        descriptor: "Landroid/os/IInterface;",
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
        descriptor: "Landroid/os/Binder;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/IBinder;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base Binder.java#getCallingUid
            MethodSpec {
                name: "getCallingUid",
                proto: "()I",
                handler: get_calling_uid,
            },
            // cite: frameworks-base Binder.java#Binder
            MethodSpec {
                name: "<init>",
                proto: "()V",
                handler: init,
            },
            // cite: frameworks-base Binder.java#Binder
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/lang/String;)V",
                handler: init_with_descriptor,
            },
            // cite: frameworks-base Binder.java#attachInterface
            MethodSpec {
                name: "attachInterface",
                proto: "(Landroid/os/IInterface;Ljava/lang/String;)V",
                handler: attach_interface,
            },
            // cite: frameworks-base Binder.java#getInterfaceDescriptor
            MethodSpec {
                name: "getInterfaceDescriptor",
                proto: "()Ljava/lang/String;",
                handler: get_interface_descriptor,
            },
            // cite: frameworks-base Binder.java#queryLocalInterface
            MethodSpec {
                name: "queryLocalInterface",
                proto: "(Ljava/lang/String;)Landroid/os/IInterface;",
                handler: query_local_interface,
            },
            // cite: frameworks-base Binder.java#transact
            MethodSpec {
                name: "transact",
                proto: "(ILandroid/os/Parcel;Landroid/os/Parcel;I)Z",
                handler: transact,
            },
            // cite: frameworks-base Binder.java#onTransact
            MethodSpec {
                name: "onTransact",
                proto: "(ILandroid/os/Parcel;Landroid/os/Parcel;I)Z",
                handler: on_transact,
            },
        ],
    },
];

fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

// cite: frameworks-base Binder.java#getCallingUid
fn get_calling_uid(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let uid = call
        .parcel()
        .calling_uid
        .unwrap_or_else(|| call.vm().process_uid());
    Ok(Some(DexExecutionResult::Int(uid)))
}

fn init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn store(call: &FrameworkCall<'_>, owner: DexValue, descriptor: Option<Rc<str>>) {
    let Some(binder) = call.arg(0) else {
        return;
    };
    call.parcel_mut().binders.insert_value(
        binder,
        BinderState {
            owner,
            descriptor,
            host_callback: false,
        },
    );
}

// cite: frameworks-base Binder.java#Binder
fn init_with_descriptor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let descriptor = match call.arg(1) {
        Some(DexValue::String(text)) => Some(text.clone()),
        Some(value) if is_null(value) => None,
        _ => return Ok(None),
    };
    store(call, DexValue::Null, descriptor);
    Ok(Some(DexExecutionResult::Void))
}

fn attach_interface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(owner), Some(descriptor)) = (call.arg(1).cloned(), call.arg(2)) else {
        return Ok(None);
    };
    let descriptor = match descriptor {
        DexValue::String(text) => Some(text.clone()),
        value if is_null(value) => None,
        _ => return Ok(None),
    };
    let owner = if is_null(&owner) {
        DexValue::Null
    } else {
        owner
    };
    store(call, owner, descriptor);
    Ok(Some(DexExecutionResult::Void))
}

fn descriptor_of(call: &FrameworkCall<'_>) -> Option<Rc<str>> {
    let binder = call.arg(0)?;
    call.parcel().binders.get_value(binder)?.descriptor.clone()
}

fn get_interface_descriptor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let value = descriptor_of(call).map_or(DexValue::Null, DexValue::String);
    Ok(Some(DexExecutionResult::Value(value)))
}

fn query_local_interface(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(wanted)) = call.arg(1) else {
        return Ok(None);
    };
    let state = call.parcel();
    let owner = call
        .arg(0)
        .and_then(|binder| state.binders.get_value(binder))
        .filter(|binder| binder.descriptor.as_deref() == Some(wanted.as_ref()))
        .map_or(DexValue::Null, |binder| binder.owner.clone());
    Ok(Some(DexExecutionResult::Value(owner)))
}

// cite: frameworks-base Binder.java#transact
fn transact(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([binder, code, data, reply, flags]) = call.args() else {
        return Ok(None);
    };
    let (binder, code, data, reply, flags) = (
        binder.clone(),
        code.clone(),
        data.clone(),
        reply.clone(),
        flags.clone(),
    );
    if !is_null(&data) {
        rewind(call, &data);
    }
    let Some(class) = call.value_class_descriptor(&binder).map(str::to_owned) else {
        return Ok(None);
    };
    let on_transact = DexMethodId {
        class_descriptor: class.clone(),
        name: "onTransact".to_owned(),
        proto: DexProto {
            shorty: "ZILLI".to_owned(),
            return_type: "Z".to_owned(),
            parameters: vec![
                "I".to_owned(),
                "Landroid/os/Parcel;".to_owned(),
                "Landroid/os/Parcel;".to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let Some(resolved) = call
        .vm()
        .resolve_exact_method_in_class_hierarchy(&class, &on_transact)?
    else {
        return Ok(None);
    };
    let depth = call.depth() + 1;
    let result = call.vm().execute_method(
        None,
        &resolved,
        Some(&[binder, code, data, reply.clone(), flags]),
        depth,
    )?;
    if matches!(result, DexExecutionResult::Throw(_)) {
        return Ok(Some(result));
    }
    if !is_null(&reply) {
        rewind(call, &reply);
    }
    Ok(Some(result))
}

fn rewind(call: &FrameworkCall<'_>, parcel: &DexValue) {
    if let Some(data) = call.parcel_mut().parcels.get_value_mut(parcel) {
        data.set_position(0);
    }
}

// cite: frameworks-base Binder.java#onTransact
fn on_transact(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([binder, DexValue::Int(code), data, reply, _]) = call.args() else {
        return Ok(None);
    };
    if *code == DUMP_TRANSACTION || *code == SHELL_COMMAND_TRANSACTION {
        return Ok(None);
    }
    if *code != INTERFACE_TRANSACTION {
        let received = {
            let state = call.parcel();
            state
                .binders
                .get_value(binder)
                .is_some_and(|binder| binder.host_callback)
                .then(|| state.parcels.get_value(data).cloned())
                .flatten()
        };
        let handled = received.is_some();
        if let Some(received) = received {
            call.parcel_mut().host_inbox.push((*code, received));
        }
        return Ok(Some(DexExecutionResult::Int(i32::from(handled))));
    }
    let reply = reply.clone();
    let descriptor = descriptor_of(call).map(|text| text.to_string());
    let written = call
        .parcel_mut()
        .parcels
        .get_value_mut(&reply)
        .map(|parcel| parcel.write_string(descriptor.as_deref()));
    Ok(written.map(|()| DexExecutionResult::Int(1)))
}
