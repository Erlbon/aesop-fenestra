use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::net::errors;
use crate::framework::java::security::cert::{certificate_chain_der, CERTIFICATE_EXCEPTION};
use crate::framework::java::security::key_store::key_store_trust_anchors;
use crate::framework::java::security::NO_SUCH_ALGORITHM_EXCEPTION;
use crate::framework::state::{verify_chain_native, TrustAnchors};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

use super::values::{is_null_reference, string_value, text_of};

pub(crate) const X509_TRUST_MANAGER: &str = "Ljavax/net/ssl/X509TrustManager;";
pub(crate) const TRUST_MANAGER_IMPL: &str = "Ljavax/net/ssl/DefaultX509TrustManager;";
const TRUST_MANAGER: &str = "Ljavax/net/ssl/TrustManager;";
const TRUST_MANAGER_FACTORY: &str = "Ljavax/net/ssl/TrustManagerFactory;";
const DEFAULT_ALGORITHM: &str = "PKIX";

const fn interface(
    descriptor: &'static str,
    interfaces: &'static [&'static str],
) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: None,
        interfaces,
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    }
}

// cite: libcore TrustManager.java#TrustManager
// cite: libcore X509TrustManager.java#checkServerTrusted, getAcceptedIssuers
// cite: libcore KeyManager.java#KeyManager
// cite: libcore HostnameVerifier.java#verify
// cite: libcore TrustManagerFactory.java#getInstance, getDefaultAlgorithm, init, getTrustManagers, getAlgorithm
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    interface(TRUST_MANAGER, &[]),
    interface(X509_TRUST_MANAGER, &[TRUST_MANAGER]),
    interface("Ljavax/net/ssl/KeyManager;", &[]),
    interface("Ljavax/net/ssl/HostnameVerifier;", &[]),
    FrameworkClassSpec {
        descriptor: TRUST_MANAGER_IMPL,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[X509_TRUST_MANAGER],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "checkServerTrusted",
            proto: "([Ljava/security/cert/X509Certificate;Ljava/lang/String;)V",
            handler: trust_manager_check_server_trusted,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/net/http/X509TrustManagerExtensions;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base X509TrustManagerExtensions.java#X509TrustManagerExtensions, checkServerTrusted
            MethodSpec {
                name: "<init>",
                proto: "(Ljavax/net/ssl/X509TrustManager;)V",
                handler: extensions_init,
            },
            MethodSpec {
                name: "checkServerTrusted",
                proto: "([Ljava/security/cert/X509Certificate;Ljava/lang/String;Ljava/lang/String;)Ljava/util/List;",
                handler: extensions_check_server_trusted,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: TRUST_MANAGER_FACTORY,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getDefaultAlgorithm",
                proto: "()Ljava/lang/String;",
                handler: factory_get_default_algorithm,
            },
            MethodSpec {
                name: "getInstance",
                proto: "(Ljava/lang/String;)Ljavax/net/ssl/TrustManagerFactory;",
                handler: factory_get_instance,
            },
            MethodSpec {
                name: "init",
                proto: "(Ljava/security/KeyStore;)V",
                handler: factory_init_key_store,
            },
            MethodSpec {
                name: "getTrustManagers",
                proto: "()[Ljavax/net/ssl/TrustManager;",
                handler: factory_get_trust_managers,
            },
            MethodSpec {
                name: "getAlgorithm",
                proto: "()Ljava/lang/String;",
                handler: factory_get_algorithm,
            },
        ],
    },
];

fn factory_get_default_algorithm(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_value(
        DEFAULT_ALGORITHM,
    ))))
}

fn factory_get_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(algorithm) = call.arg(0).and_then(|value| text_of(call, value)) else {
        return Ok(None);
    };
    if !algorithm.eq_ignore_ascii_case(DEFAULT_ALGORITHM) && !algorithm.eq_ignore_ascii_case("X509")
    {
        return Ok(Some(errors::throw(
            call,
            NO_SUCH_ALGORITHM_EXCEPTION,
            &format!("{algorithm} TrustManagerFactory not available"),
        )));
    }
    Ok(Some(DexExecutionResult::Value(
        call.alloc_object(TRUST_MANAGER_FACTORY),
    )))
}

fn factory_init_key_store(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(store)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let anchors = if is_null_reference(store) {
        TrustAnchors::Bundled
    } else {
        match key_store_trust_anchors(call, store) {
            Some(anchors) => anchors,
            None => return Ok(None),
        }
    };
    let key = call.value_identity_key(receiver);
    call.io_net_mut().trust_anchors.insert(key, anchors);
    Ok(Some(DexExecutionResult::Void))
}

fn factory_get_trust_managers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let anchors = trust_anchors_of(call, receiver);
    let manager = call.alloc_object(TRUST_MANAGER_IMPL);
    let manager_key = call.value_identity_key(&manager);
    call.io_net_mut().trust_anchors.insert(manager_key, anchors);
    Ok(Some(DexExecutionResult::Value(
        call.vm()
            .allocate_filled_array("[Ljavax/net/ssl/TrustManager;".to_owned(), vec![manager]),
    )))
}

fn factory_get_algorithm(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_value(
        DEFAULT_ALGORITHM,
    ))))
}

fn trust_manager_check_server_trusted(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(chain) = call.arg(1) else {
        return Ok(None);
    };
    let Some(chain) = certificate_chain_der(call, chain) else {
        return Ok(None);
    };
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let anchors = trust_anchors_of(call, receiver);
    Ok(Some(match verify_chain_native(&chain, None, &anchors) {
        Ok(()) => DexExecutionResult::Void,
        Err(detail) => errors::throw(call, CERTIFICATE_EXCEPTION, &detail),
    }))
}

fn extensions_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(manager)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if !is_default_trust_manager(call, manager) {
        return Ok(None);
    }
    let anchors = trust_anchors_of(call, manager);
    let key = call.value_identity_key(receiver);
    call.io_net_mut().trust_anchors.insert(key, anchors);
    Ok(Some(DexExecutionResult::Void))
}

fn extensions_check_server_trusted(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(chain_value), Some(host)) = (
        call.arg(0),
        call.arg(1),
        call.arg(3).and_then(|host| text_of(call, host)),
    ) else {
        return Ok(None);
    };
    let Some(chain) = certificate_chain_der(call, chain_value) else {
        return Ok(None);
    };
    let anchors = trust_anchors_of(call, receiver);
    if let Err(detail) = verify_chain_native(&chain, Some(&host), &anchors) {
        return Ok(Some(errors::throw(call, CERTIFICATE_EXCEPTION, &detail)));
    }
    let Some(certificates) = call.vm().array_to_vec(chain_value) else {
        return Ok(None);
    };
    let list = call.alloc_object("Ljava/util/ArrayList;");
    call.collections_mut()
        .list_entries
        .insert_value(&list, certificates);
    Ok(Some(DexExecutionResult::Value(list)))
}

pub(crate) fn trust_anchors_of(call: &FrameworkCall<'_>, value: &DexValue) -> TrustAnchors {
    let key = call.value_identity_key(value);
    call.io_net()
        .trust_anchors
        .get(&key)
        .cloned()
        .unwrap_or(TrustAnchors::Bundled)
}

pub(crate) fn is_default_trust_manager(call: &FrameworkCall<'_>, manager: &DexValue) -> bool {
    call.value_class_descriptor(manager) == Some(TRUST_MANAGER_IMPL)
}
