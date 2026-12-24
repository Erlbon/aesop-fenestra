use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::java::net::errors;
use crate::framework::java::security::cert::certificate_der;
use crate::framework::javax::net::ssl::values::{is_null_reference, string_value, text_of};
use crate::framework::state::{KeyStoreState, TrustAnchors};
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

const KEY_STORE: &str = "Ljava/security/KeyStore;";
const KEY_STORE_EXCEPTION: &str = "Ljava/security/KeyStoreException;";
const SYSTEM_STORE_TYPE: &str = "AndroidCAStore";
const STORE_TYPES: &[&str] = &[SYSTEM_STORE_TYPE, "BKS", "PKCS12"];

// cite: libcore KeyStore.java#KeyStore, getDefaultType, getInstance, load, setCertificateEntry
// cite: libcore KeyStoreException.java#KeyStoreException
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: KEY_STORE_EXCEPTION,
        superclass: Some("Ljava/security/GeneralSecurityException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: KEY_STORE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getDefaultType",
                proto: "()Ljava/lang/String;",
                handler: key_store_get_default_type,
            },
            MethodSpec {
                name: "getInstance",
                proto: "(Ljava/lang/String;)Ljava/security/KeyStore;",
                handler: key_store_get_instance,
            },
            MethodSpec {
                name: "load",
                proto: "(Ljava/io/InputStream;[C)V",
                handler: key_store_load,
            },
            MethodSpec {
                name: "setCertificateEntry",
                proto: "(Ljava/lang/String;Ljava/security/cert/Certificate;)V",
                handler: key_store_set_certificate_entry,
            },
        ],
    },
];

pub(super) fn key_store_get_default_type(
    _call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_value("BKS"))))
}

fn key_store_get_instance(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(store_type) = call.arg(0).and_then(|value| text_of(call, value)) else {
        return Ok(None);
    };
    if !STORE_TYPES.contains(&store_type.as_str()) {
        return Ok(Some(errors::throw(
            call,
            KEY_STORE_EXCEPTION,
            &format!("{store_type} not found"),
        )));
    }
    let store = call.alloc_object(KEY_STORE);
    let key = call.value_identity_key(&store);
    call.io_net_mut().key_stores.insert(
        key,
        KeyStoreState {
            store_type,
            loaded: false,
            certificates: Vec::new(),
        },
    );
    Ok(Some(DexExecutionResult::Value(store)))
}

fn key_store_load(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(stream)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let from_stream = !is_null_reference(stream);
    let key = call.value_identity_key(receiver);
    let store_type = match call.io_net().key_stores.get(&key) {
        Some(state) => state.store_type.clone(),
        None => return Ok(None),
    };
    if from_stream && store_type == SYSTEM_STORE_TYPE {
        return Ok(Some(errors::throw(
            call,
            errors::ILLEGAL_ARGUMENT_EXCEPTION,
            "AndroidCAStore does not load from a stream",
        )));
    }
    if from_stream {
        return Ok(None);
    }
    if let Some(state) = call.io_net_mut().key_stores.get_mut(&key) {
        state.loaded = true;
        state.certificates.clear();
    }
    Ok(Some(DexExecutionResult::Void))
}

fn key_store_set_certificate_entry(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(alias), Some(certificate)) = (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let Some(alias) = text_of(call, alias) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let (store_type, loaded) = match call.io_net().key_stores.get(&key) {
        Some(state) => (state.store_type.clone(), state.loaded),
        None => return Ok(None),
    };
    if !loaded {
        return Ok(Some(errors::throw(
            call,
            KEY_STORE_EXCEPTION,
            "KeyStore was not initialized",
        )));
    }
    if store_type == SYSTEM_STORE_TYPE {
        return Ok(Some(errors::throw(
            call,
            "Ljava/lang/UnsupportedOperationException;",
            "AndroidCAStore is read-only",
        )));
    }
    let Some(der) = certificate_der(call, certificate) else {
        return Ok(None);
    };
    let mut io_net = call.io_net_mut();
    let Some(state) = io_net.key_stores.get_mut(&key) else {
        return Ok(None);
    };
    match state
        .certificates
        .iter_mut()
        .find(|(name, _)| *name == alias)
    {
        Some(entry) => entry.1 = der,
        None => state.certificates.push((alias, der)),
    }
    Ok(Some(DexExecutionResult::Void))
}

pub(crate) fn key_store_trust_anchors(
    call: &FrameworkCall<'_>,
    store: &DexValue,
) -> Option<TrustAnchors> {
    let key = call.value_identity_key(store);
    let io_net = call.io_net();
    let state = io_net.key_stores.get(&key)?;
    if state.loaded && state.store_type == SYSTEM_STORE_TYPE {
        return Some(TrustAnchors::Bundled);
    }
    Some(TrustAnchors::Certificates(
        state
            .certificates
            .iter()
            .map(|(_, der)| der.clone())
            .collect(),
    ))
}
