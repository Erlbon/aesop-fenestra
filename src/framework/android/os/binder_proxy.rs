use std::rc::Rc;

use crate::dex::{DexFieldId, DexMethodId, DexProto};
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexInvokeKind, DexValue};
use crate::error::Result;
use crate::framework::helpers::value_class_descriptor;
use crate::framework::state::{BinderHub, ParcelData, StrongBinder, EXCEPTION_CODES};
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkFieldContext, InstanceFieldSpec, MethodSpec,
    ACC_FINAL, ACC_PUBLIC,
};

use super::binder::INTERFACE_TRANSACTION;

const PROXY: &str = "Landroid/os/BinderProxy;";
const PARCEL: &str = "Landroid/os/Parcel;";
const FLAG_ONEWAY: i32 = 1;

// cite: frameworks-base BinderProxy.java#BinderProxy, transact, queryLocalInterface
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: PROXY,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Landroid/os/IBinder;"],
    modifiers: ACC_PUBLIC | ACC_FINAL,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[InstanceFieldSpec {
        name: "mHandle",
        type_descriptor: "I",
        default: default_zero,
        writable: true,
    }],
    methods: &[
        // cite: frameworks-base BinderProxy.java#transact
        MethodSpec {
            name: "transact",
            proto: "(ILandroid/os/Parcel;Landroid/os/Parcel;I)Z",
            handler: transact,
        },
        // cite: frameworks-base BinderProxy.java#getInterfaceDescriptor
        MethodSpec {
            name: "getInterfaceDescriptor",
            proto: "()Ljava/lang/String;",
            handler: get_interface_descriptor,
        },
        // cite: frameworks-base BinderProxy.java#queryLocalInterface
        MethodSpec {
            name: "queryLocalInterface",
            proto: "(Ljava/lang/String;)Landroid/os/IInterface;",
            handler: query_local_interface,
        },
    ],
}];

fn default_zero(_ctx: &FrameworkFieldContext<'_>, _object: &DexValue) -> Option<DexValue> {
    Some(DexValue::Int(0))
}

fn handle_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: PROXY.to_owned(),
        name: "mHandle".to_owned(),
        type_descriptor: "I".to_owned(),
    }
}

pub(crate) fn new_proxy(vm: &dyn FrameworkVm, handle: i32) -> DexValue {
    let proxy = vm.allocate_object(PROXY.to_owned());
    vm.write_stored_instance_field(&proxy, &handle_field(), DexValue::Int(handle));
    proxy
}

fn is_null(value: &DexValue) -> bool {
    matches!(value, DexValue::Null | DexValue::Int(0))
}

struct RemoteReply {
    handled: bool,
    reply: ParcelData,
}

pub(crate) struct HostTransactReply {
    pub(crate) handled: bool,
    pub(crate) reply_size: usize,
    pub(crate) exception: Option<(i32, Option<String>)>,
}

// cite: frameworks-base Binder.java#execTransact
// cite: frameworks-base Parcel.java#readException
pub(crate) fn transact_from_host(
    client: &dyn FrameworkVm,
    server: &dyn FrameworkVm,
    binder: &DexValue,
    code: i32,
    data: &ParcelData,
) -> Result<Option<HostTransactReply>> {
    let hub = client.framework().parcel.borrow().hub.clone();
    let Some(answer) = exec_transact(client, server, &hub, binder, code, data, 0, 0)? else {
        return Ok(None);
    };
    let mut reply = answer.reply;
    let reply_size = reply.size();
    reply.set_position(0);
    let exception = match reply.read_i32() {
        0 => None,
        exception_code => Some((exception_code, reply.read_string())),
    };
    Ok(Some(HostTransactReply {
        handled: answer.handled,
        reply_size,
        exception,
    }))
}

// cite: frameworks-base android_util_Binder.cpp#android_os_BinderProxy_transact
pub(crate) fn transact_handle_from_host(
    client: &dyn FrameworkVm,
    handle: i32,
    code: i32,
    data: &ParcelData,
) -> Result<Option<HostTransactReply>> {
    let hub = client.framework().parcel.borrow().hub.clone();
    let Some((server, binder)) = hub.endpoint(handle) else {
        return Ok(None);
    };
    transact_from_host(client, &*server, &binder, code, data)
}

pub(crate) fn proxy_handle(call: &FrameworkCall<'_>, value: &DexValue) -> Option<i32> {
    if call.value_class_descriptor(value) != Some(PROXY) {
        return None;
    }
    match call.read_field(value, &handle_field()) {
        Some(DexValue::Int(handle)) => Some(handle),
        _ => None,
    }
}

fn same_vm(a: &dyn FrameworkVm, b: &dyn FrameworkVm) -> bool {
    std::ptr::from_ref(a).cast::<()>() == std::ptr::from_ref(b).cast::<()>()
}

// cite: bionic binder.h#BINDER_TYPE_HANDLE, BINDER_TYPE_BINDER
fn translate(
    parcel: &ParcelData,
    hub: &BinderHub,
    from: &dyn FrameworkVm,
    to: &dyn FrameworkVm,
) -> Option<ParcelData> {
    parcel.translated(|object| match object {
        StrongBinder::Local(cookie) => {
            let binder = from
                .framework()
                .parcel
                .borrow()
                .local_binders
                .get(&cookie)?
                .clone();
            Some(StrongBinder::Handle(
                hub.handle_for(&from.shared()?, &binder),
            ))
        }
        StrongBinder::Handle(handle) => {
            let (owner, binder) = hub.endpoint(handle)?;
            if !same_vm(&*owner, to) {
                return Some(StrongBinder::Handle(handle));
            }
            let DexValue::Object(object) = &binder else {
                return None;
            };
            to.framework()
                .parcel
                .borrow_mut()
                .local_binders
                .insert(object.id, binder.clone());
            Some(StrongBinder::Local(object.id))
        }
        StrongBinder::Null => None,
    })
}

// cite: frameworks-base android_util_Binder.cpp#android_os_BinderProxy_transact
fn remote_transact(
    call: &FrameworkCall<'_>,
    proxy: &DexValue,
    code: i32,
    data: &ParcelData,
    flags: i32,
) -> Result<Option<RemoteReply>> {
    let Some(handle) = proxy_handle(call, proxy) else {
        return Ok(None);
    };
    let hub = call.parcel().hub.clone();
    let Some((server, binder)) = hub.endpoint(handle) else {
        return Ok(None);
    };
    exec_transact(
        call.vm(),
        &*server,
        &hub,
        &binder,
        code,
        data,
        flags,
        call.depth() + 1,
    )
}

// cite: frameworks-base Binder.java#execTransact, execTransactInternal
// cite: frameworks-base android_util_Binder.cpp#JavaBBinder
#[allow(clippy::too_many_arguments)]
fn exec_transact(
    client: &dyn FrameworkVm,
    server: &dyn FrameworkVm,
    hub: &BinderHub,
    binder: &DexValue,
    code: i32,
    data: &ParcelData,
    flags: i32,
    depth: usize,
) -> Result<Option<RemoteReply>> {
    let calling_uid = client.process_uid();
    let Some(incoming) = translate(data, hub, client, server) else {
        return Ok(None);
    };
    let Some(class) = value_class_descriptor(binder).map(str::to_owned) else {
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
                PARCEL.to_owned(),
                PARCEL.to_owned(),
                "I".to_owned(),
            ],
        },
    };
    let resolved = server.resolve_exact_method_in_class_hierarchy(&class, &on_transact)?;

    let data_parcel = server.allocate_object(PARCEL.to_owned());
    let reply_parcel = server.allocate_object(PARCEL.to_owned());
    let previous_uid = {
        let mut state = server.framework().parcel.borrow_mut();
        state.parcels.insert_value(&data_parcel, incoming);
        state
            .parcels
            .insert_value(&reply_parcel, ParcelData::default());
        state.calling_uid.replace(calling_uid)
    };
    let arguments = [
        binder.clone(),
        DexValue::Int(code),
        data_parcel,
        reply_parcel.clone(),
        DexValue::Int(flags),
    ];
    let result = match &resolved {
        Some(resolved) => server.execute_method(None, resolved, Some(&arguments), depth),
        // cite: frameworks-base Binder.java#onTransact
        None => {
            let mut builtin = on_transact.clone();
            builtin.class_descriptor = "Landroid/os/Binder;".to_owned();
            let invocation = DexInvocation {
                kind: DexInvokeKind::Virtual,
                range: false,
                method_index: 0,
                argument_registers: Default::default(),
                arguments: arguments.into_iter().collect(),
            };
            Ok(server
                .invoke_builtin_method(&builtin, Some(&invocation))
                .unwrap_or(DexExecutionResult::Int(0)))
        }
    };
    server.framework().parcel.borrow_mut().calling_uid = previous_uid;

    let handled = match result? {
        DexExecutionResult::Int(value) | DexExecutionResult::Value(DexValue::Int(value)) => {
            value != 0
        }
        DexExecutionResult::Throw(exception) => {
            if flags & FLAG_ONEWAY == 0 {
                let Some((exception_code, _)) = EXCEPTION_CODES
                    .iter()
                    .find(|(_, class)| server.value_matches_type(&exception, class))
                else {
                    return Ok(Some(RemoteReply {
                        handled: false,
                        reply: ParcelData::default(),
                    }));
                };
                let message = server
                    .read_stored_instance_field(
                        &exception,
                        &DexFieldId {
                            class_descriptor: "Ljava/lang/Throwable;".to_owned(),
                            name: "detailMessage".to_owned(),
                            type_descriptor: "Ljava/lang/String;".to_owned(),
                        },
                    )
                    .and_then(|value| match value {
                        DexValue::String(text) => Some(text),
                        _ => None,
                    });
                let mut state = server.framework().parcel.borrow_mut();
                if let Some(reply) = state.parcels.get_value_mut(&reply_parcel) {
                    reply.clear();
                    reply.write_exception(*exception_code, message.as_deref());
                }
            }
            true
        }
        _ => return Ok(None),
    };
    let answer = server
        .framework()
        .parcel
        .borrow()
        .parcels
        .get_value(&reply_parcel)
        .cloned();
    let Some(reply) = answer.and_then(|reply| translate(&reply, hub, server, client)) else {
        return Ok(None);
    };
    crate::trace::event(
        "binder",
        format!(
            "transact {class} code {code}: {} data bytes, handled {handled}, {} reply bytes\ndata words: {}",
            data.size(),
            reply.size(),
            data.as_bytes()
                .chunks(4)
                .map(|word| word
                    .iter()
                    .rev()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>())
                .collect::<Vec<_>>()
                .join(" ")
        ),
    );
    Ok(Some(RemoteReply { handled, reply }))
}

fn transact(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([proxy, DexValue::Int(code), data, reply, DexValue::Int(flags)]) = call.args() else {
        return Ok(None);
    };
    let (proxy, code, data, reply, flags) =
        (proxy.clone(), *code, data.clone(), reply.clone(), *flags);
    if is_null(&data) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/NullPointerException;"),
        )));
    }
    let Some(payload) = call.parcel().parcels.get_value(&data).cloned() else {
        return Ok(None);
    };
    let Some(answer) = remote_transact(call, &proxy, code, &payload, flags)? else {
        return Ok(None);
    };
    if !is_null(&reply) && flags & FLAG_ONEWAY == 0 {
        let mut state = call.parcel_mut();
        let Some(parcel) = state.parcels.get_value_mut(&reply) else {
            return Ok(None);
        };
        *parcel = answer.reply;
    }
    Ok(Some(DexExecutionResult::Int(i32::from(answer.handled))))
}

// cite: frameworks-base BinderProxy.java#getInterfaceDescriptor
// cite: frameworks-base Binder.java#onTransact, INTERFACE_TRANSACTION
fn get_interface_descriptor(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(proxy) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let Some(answer) = remote_transact(
        call,
        &proxy,
        INTERFACE_TRANSACTION,
        &ParcelData::default(),
        0,
    )?
    else {
        return Ok(None);
    };
    if !answer.handled {
        return Ok(None);
    }
    let mut reply = answer.reply;
    let descriptor = reply
        .read_string()
        .map_or(DexValue::Null, |text| DexValue::String(Rc::from(text)));
    Ok(Some(DexExecutionResult::Value(descriptor)))
}

fn query_local_interface(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}
