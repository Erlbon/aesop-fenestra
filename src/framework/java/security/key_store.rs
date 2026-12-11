use crate::dex_interpreter::DexExecutionResult;
use crate::error::Result;
use crate::framework::javax::net::ssl::values::string_value;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: libcore KeyStore.java#KeyStore, getDefaultType
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/security/KeyStore;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[MethodSpec {
        name: "getDefaultType",
        proto: "()Ljava/lang/String;",
        handler: key_store_get_default_type,
    }],
}];

fn key_store_get_default_type(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_value("BKS"))))
}
