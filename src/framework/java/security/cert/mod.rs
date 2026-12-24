pub(crate) mod der;
pub(crate) mod factory;

use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::javax::net::ssl::values::{
    array_list, byte_array, field, read_byte_array, string_value,
};
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_PUBLIC,
};

pub(crate) const CERTIFICATE: &str = "Ljava/security/cert/Certificate;";
pub(crate) const X509_CERTIFICATE: &str = "Ljava/security/cert/X509Certificate;";
pub(crate) const X509_CERTIFICATE_IMPL: &str = "Ljava/security/cert/DefaultX509Certificate;";
pub(crate) const CERTIFICATE_EXCEPTION: &str = "Ljava/security/cert/CertificateException;";
pub(crate) const X509_CERTIFICATE_ARRAY: &str = "[Ljava/security/cert/X509Certificate;";
pub(crate) const CERTIFICATE_ARRAY: &str = "[Ljava/security/cert/Certificate;";

const fn exception_class(descriptor: &'static str, superclass: &'static str) -> FrameworkClassSpec {
    FrameworkClassSpec {
        descriptor,
        superclass: Some(superclass),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    }
}

// cite: libcore CertificateException.java#CertificateException
// cite: libcore CertificateEncodingException.java#CertificateEncodingException
// cite: libcore CertificateParsingException.java#CertificateParsingException
// cite: libcore Certificate.java#getType, getEncoded, getPublicKey, equals, hashCode
// cite: libcore PublicKey.java#PublicKey
// cite: libcore X509Certificate.java#getSubjectAlternativeNames
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    exception_class(
        CERTIFICATE_EXCEPTION,
        "Ljava/security/GeneralSecurityException;",
    ),
    exception_class(
        "Ljava/security/cert/CertificateEncodingException;",
        CERTIFICATE_EXCEPTION,
    ),
    exception_class(
        "Ljava/security/cert/CertificateParsingException;",
        CERTIFICATE_EXCEPTION,
    ),
    FrameworkClassSpec {
        descriptor: PUBLIC_KEY,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "getEncoded",
            proto: "()[B",
            handler: public_key_get_encoded,
        }],
    },
    FrameworkClassSpec {
        descriptor: CERTIFICATE,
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
                handler: certificate_get_type,
            },
            MethodSpec {
                name: "getEncoded",
                proto: "()[B",
                handler: certificate_get_encoded,
            },
            MethodSpec {
                name: "getPublicKey",
                proto: "()Ljava/security/PublicKey;",
                handler: certificate_get_public_key,
            },
            MethodSpec {
                name: "equals",
                proto: "(Ljava/lang/Object;)Z",
                handler: certificate_equals,
            },
            MethodSpec {
                name: "hashCode",
                proto: "()I",
                handler: certificate_hash_code,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: X509_CERTIFICATE,
        superclass: Some(CERTIFICATE),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: methods![
            "getSubjectAlternativeNames" "()Ljava/util/Collection;" => certificate_get_subject_alternative_names,
            "getSubjectX500Principal" "()Ljavax/security/auth/x500/X500Principal;" => |call| principal(call, der::subject_name),
            "getIssuerX500Principal" "()Ljavax/security/auth/x500/X500Principal;" => |call| principal(call, der::issuer_name),
        ],
    },
    FrameworkClassSpec {
        descriptor: X509_CERTIFICATE_IMPL,
        superclass: Some(X509_CERTIFICATE),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
];

const PUBLIC_KEY: &str = "Ljava/security/PublicKey;";

fn public_key_field() -> crate::dex::DexFieldId {
    field(PUBLIC_KEY, "encoded", "[B")
}

fn certificate_get_public_key(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(certificate) = call.arg(0).cloned() else {
        return Ok(None);
    };
    let Some(der) = certificate_der(call, &certificate) else {
        return Ok(None);
    };
    let Some(info) = der::subject_public_key_info(&der) else {
        return Ok(None);
    };
    let key = call.alloc_object(PUBLIC_KEY);
    let bytes = byte_array(call, info);
    call.write_field(&key, &public_key_field(), bytes);
    Ok(Some(DexExecutionResult::Value(key)))
}

fn public_key_get_encoded(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(key) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(key, &public_key_field())
        .map(DexExecutionResult::Value))
}

fn encoded_field() -> crate::dex::DexFieldId {
    field(X509_CERTIFICATE_IMPL, "encoded", "[B")
}

pub(crate) fn new_certificate(call: &FrameworkCall<'_>, der: &[u8]) -> DexValue {
    let certificate = call.alloc_object(X509_CERTIFICATE_IMPL);
    let bytes = byte_array(call, der);
    call.write_field(&certificate, &encoded_field(), bytes);
    certificate
}

pub(crate) fn certificate_der(call: &FrameworkCall<'_>, certificate: &DexValue) -> Option<Vec<u8>> {
    let array = call.read_field(certificate, &encoded_field())?;
    read_byte_array(call, &array)
}

pub(crate) fn certificate_chain_der(
    call: &FrameworkCall<'_>,
    array: &DexValue,
) -> Option<Vec<Vec<u8>>> {
    let entries = call.vm().array_to_vec(array)?;
    entries
        .iter()
        .map(|entry| certificate_der(call, entry))
        .collect()
}

pub(crate) fn certificate_array(
    call: &FrameworkCall<'_>,
    descriptor: &str,
    chain: &[Vec<u8>],
) -> DexValue {
    let values = chain
        .iter()
        .map(|der| new_certificate(call, der))
        .collect::<Vec<_>>();
    call.vm()
        .allocate_filled_array(descriptor.to_owned(), values)
}

fn certificate_get_type(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(string_value("X.509"))))
}

fn certificate_get_encoded(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(der) = certificate_der(call, receiver) else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(byte_array(call, &der))))
}

fn certificate_equals(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(other)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    if call.value_identity_key(receiver) == call.value_identity_key(other) {
        return Ok(Some(DexExecutionResult::Int(1)));
    }
    let left = certificate_der(call, receiver);
    let right = certificate_der(call, other);
    Ok(Some(DexExecutionResult::Int(i32::from(
        left.is_some() && left == right,
    ))))
}

fn certificate_hash_code(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(der) = certificate_der(call, receiver) else {
        return Ok(None);
    };
    let hash = der.iter().fold(0i32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(i32::from(*byte as i8))
    });
    Ok(Some(DexExecutionResult::Int(hash)))
}

fn principal(
    call: &FrameworkCall<'_>,
    name: impl Fn(&[u8]) -> Option<&[u8]>,
) -> Result<Option<DexExecutionResult>> {
    let certificate = call
        .arg(0)
        .and_then(|certificate| certificate_der(call, certificate));
    let Some(name) = certificate.as_deref().and_then(name) else {
        return Ok(None);
    };
    let principal = call.vm().new_java_object(
        "Ljavax/security/auth/x500/X500Principal;",
        &["[B"],
        &[byte_array(call, name)],
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Value(principal)))
}

fn certificate_get_subject_alternative_names(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(der) = certificate_der(call, receiver) else {
        return Ok(None);
    };
    let Some(names) = der::subject_alternative_names(&der) else {
        let exception = call.alloc_object("Ljava/security/cert/CertificateParsingException;");
        call.write_field(
            &exception,
            &crate::framework::java::net::errors::detail_message_field(),
            DexValue::String(Rc::from("unable to parse subjectAlternativeName extension")),
        );
        return Ok(Some(DexExecutionResult::Throw(exception)));
    };
    if names.is_empty() {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    }
    let mut entries = Vec::with_capacity(names.len());
    for name in &names {
        let code = DexValue::Reference(Rc::from(format!(
            "Ljava/lang/Integer;:{}",
            name.type_code()
        )));
        entries.push(array_list(call, vec![code, string_value(name.text())])?);
    }
    Ok(Some(DexExecutionResult::Value(array_list(call, entries)?)))
}
