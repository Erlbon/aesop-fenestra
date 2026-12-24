use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::security::cert::new_certificate;
use crate::framework::javax::net::ssl::values::{array_list, field, string_value};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_PUBLIC,
};

const CODE_SIGNER: &str = "Ljava/security/CodeSigner;";
const CERT_PATH: &str = "Ljava/security/cert/CertPath;";
const CERT_PATH_IMPL: &str = "Ljava/security/cert/DefaultCertPath;";

// cite: libcore CodeSigner.java#getSignerCertPath, getTimestamp
// cite: libcore CertPath.java#getType, getCertificates
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: CODE_SIGNER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getSignerCertPath",
                proto: "()Ljava/security/cert/CertPath;",
                handler: code_signer_get_signer_cert_path,
            },
            MethodSpec {
                name: "getTimestamp",
                proto: "()Ljava/security/Timestamp;",
                handler: code_signer_get_timestamp,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: CERT_PATH,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Serializable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getType",
                proto: "()Ljava/lang/String;",
                handler: cert_path_get_type,
            },
            MethodSpec {
                name: "getCertificates",
                proto: "()Ljava/util/List;",
                handler: cert_path_get_certificates,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: CERT_PATH_IMPL,
        superclass: Some(CERT_PATH),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

fn signer_cert_path_field() -> crate::dex::DexFieldId {
    field(CODE_SIGNER, "signerCertPath", CERT_PATH)
}

fn certificates_field() -> crate::dex::DexFieldId {
    field(CERT_PATH_IMPL, "certificates", "Ljava/util/List;")
}

pub(crate) fn new_code_signer(call: &FrameworkCall<'_>, chain: &[Vec<u8>]) -> Result<DexValue> {
    let certificates = chain.iter().map(|der| new_certificate(call, der)).collect();
    let cert_path = call.alloc_object(CERT_PATH_IMPL);
    call.write_field(
        &cert_path,
        &certificates_field(),
        array_list(call, certificates)?,
    );
    let signer = call.alloc_object(CODE_SIGNER);
    call.write_field(&signer, &signer_cert_path_field(), cert_path);
    Ok(signer)
}

fn code_signer_get_signer_cert_path(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &signer_cert_path_field())
        .map(DexExecutionResult::Value))
}

fn code_signer_get_timestamp(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Null)))
}

fn cert_path_get_type(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_value("X.509"))))
}

fn cert_path_get_certificates(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &certificates_field())
        .map(DexExecutionResult::Value))
}
