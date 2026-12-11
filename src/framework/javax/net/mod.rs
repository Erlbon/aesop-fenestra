pub(crate) mod ssl;

use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::socket::{connect_host_port, new_socket};
use crate::framework::java::net::{errors, host_wait, inet};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC};

const SOCKET_FACTORY: &str = "Ljavax/net/SocketFactory;";
const DEFAULT_SOCKET_FACTORY: &str = "Ljavax/net/DefaultSocketFactory;";

// cite: libcore SocketFactory.java#SocketFactory, getDefault, createSocket
// cite: libcore DefaultSocketFactory.java#createSocket
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: SOCKET_FACTORY,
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
                handler: socket_factory_init,
            },
            MethodSpec {
                name: "getDefault",
                proto: "()Ljavax/net/SocketFactory;",
                handler: socket_factory_get_default,
            },
            MethodSpec {
                name: "createSocket",
                proto: "()Ljava/net/Socket;",
                handler: socket_factory_create_unconnected,
            },
            MethodSpec {
                name: "createSocket",
                proto: "(Ljava/lang/String;I)Ljava/net/Socket;",
                handler: socket_factory_create_host_port,
            },
            MethodSpec {
                name: "createSocket",
                proto: "(Ljava/net/InetAddress;I)Ljava/net/Socket;",
                handler: socket_factory_create_address_port,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: DEFAULT_SOCKET_FACTORY,
        superclass: Some(SOCKET_FACTORY),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn socket_factory_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn socket_factory_get_default(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object(DEFAULT_SOCKET_FACTORY),
    )))
}

fn socket_factory_create_unconnected(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(new_socket(call))))
}

pub(crate) fn pending_socket(call: &FrameworkCall<'_>, label: &str) -> (String, DexValue) {
    let key = format!(
        "factory-socket:{label}:{}",
        host_wait::current_thread_key(call)
    );
    let existing = call.io_net().pending_values.get(&key).cloned();
    match existing {
        Some(socket) => (key, socket),
        None => {
            let socket = new_socket(call);
            call.io_net_mut()
                .pending_values
                .insert(key.clone(), socket.clone());
            (key, socket)
        }
    }
}

pub(crate) fn finish_pending_socket(
    call: &FrameworkCall<'_>,
    key: &str,
    socket: DexValue,
    outcome: Option<DexExecutionResult>,
) -> Option<DexExecutionResult> {
    let outcome = outcome?;
    if !matches!(outcome, DexExecutionResult::Parked(_)) {
        call.io_net_mut().pending_values.remove(key);
    }
    Some(match outcome {
        DexExecutionResult::Void => DexExecutionResult::Value(socket),
        other => other,
    })
}

fn socket_factory_create_host_port(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let (Some(DexValue::String(host)), Some(DexValue::Int(port))) = (call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let (key, socket) = pending_socket(call, &format!("{host}:{port}"));
    let outcome = connect_host_port(call, &socket, host, *port)?;
    Ok(finish_pending_socket(call, &key, socket, outcome))
}

fn socket_factory_create_address_port(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let (Some(address), Some(DexValue::Int(port))) = (call.arg(1), call.arg(2)) else {
        return Ok(None);
    };
    let Some(ip) = inet::inet_address_ip(call, address) else {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            "address == null",
        )));
    };
    let literal = Rc::<str>::from(ip.to_string());
    let (key, socket) = pending_socket(call, &format!("{literal}:{port}"));
    let outcome = connect_host_port(call, &socket, &literal, *port)?;
    Ok(finish_pending_socket(call, &key, socket, outcome))
}
