use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::framework::java::net::errors;
use crate::framework::java::security::cert::{certificate_array, CERTIFICATE_ARRAY};
use crate::framework::java::security::code_signer::new_code_signer;
use crate::framework::javax::net::ssl::values::{field, text_of};
use crate::framework::prelude::*;
use crate::framework::{
    methods, FrameworkCall, FrameworkClassSpec, HandlerResult, StaticFieldSpec, StaticFieldValue,
    ACC_PUBLIC,
};
use crate::jar_signature::{verify_entry, JarVerification};

const VERIFIER: &str = "Ljava/util/jar/JarVerifier;";
const JAR_FILE_ENTRY: &str = "Ljava/util/jar/JarFile$JarFileEntry;";
const DEBUG: &str = "Lsun/security/util/Debug;";

// cite: libcore JarVerifier.java#JarVerifier, beginEntry, update, doneWithMeta, nothingToVerify, getCerts, getCodeSigners, isTrustedManifestEntry, VerifierStream
// cite: libcore ManifestEntryVerifier.java#ManifestEntryVerifier
// cite: libcore SignatureFileVerifier.java#isBlockOrSF
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: VERIFIER,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: 0,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[StaticFieldSpec {
            name: "debug",
            type_descriptor: DEBUG,
            value: StaticFieldValue::Null,
        }],
        instance_fields: &[],
        methods: methods![
            "<init>" "(Ljava/lang/String;[B)V" => nothing,
            "beginEntry" "(Ljava/util/jar/JarEntry;Lsun/security/util/ManifestEntryVerifier;)V" => nothing,
            "update" "(I[BIILsun/security/util/ManifestEntryVerifier;)V" => nothing,
            "doneWithMeta" "()V" => nothing,
            "nothingToVerify" "()Z" => |_| Ok(Some(DexExecutionResult::Int(0))),
            "isTrustedManifestEntry" "(Ljava/lang/String;)Z" => |_| Ok(Some(DexExecutionResult::Int(1))),
            "getCerts" "(Ljava/util/jar/JarFile;Ljava/util/jar/JarEntry;)[Ljava/security/cert/Certificate;" => certificates,
            "getCodeSigners" "(Ljava/util/jar/JarFile;Ljava/util/jar/JarEntry;)[Ljava/security/CodeSigner;" => code_signers,
        ],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/util/jar/JarVerifier$VerifierStream;",
        superclass: Some("Ljava/io/FilterInputStream;"),
        interfaces: &[],
        modifiers: 0,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: methods![
            "<init>" "(Ljava/util/jar/Manifest;Ljava/util/jar/JarEntry;Ljava/io/InputStream;Ljava/util/jar/JarVerifier;)V" => verifier_stream,
        ],
    },
    FrameworkClassSpec {
        descriptor: "Lsun/security/util/ManifestEntryVerifier;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: methods!["<init>" "(Ljava/util/jar/Manifest;)V" => nothing],
    },
    FrameworkClassSpec {
        descriptor: "Lsun/security/util/SignatureFileVerifier;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: methods!["isBlockOrSF" "(Ljava/lang/String;)Z" => is_block_or_signature_file],
    },
];

fn nothing(_: &mut FrameworkCall<'_>) -> HandlerResult {
    Ok(Some(DexExecutionResult::Void))
}

fn is_block_or_signature_file(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let name = call.arg(0).and_then(|name| text_of(call, name));
    Ok(name.map(|name| {
        let signs = [".SF", ".DSA", ".RSA", ".EC"];
        DexExecutionResult::Int(i32::from(signs.iter().any(|end| name.ends_with(end))))
    }))
}

fn verified(
    call: &FrameworkCall<'_>,
    jar: &DexValue,
    entry: &DexValue,
) -> Option<std::result::Result<JarVerification, String>> {
    let text = |owner, class| {
        let name = call.read_field(owner, &field(class, "name", "Ljava/lang/String;"))?;
        text_of(call, &name)
    };
    let path = text(jar, "Ljava/util/zip/ZipFile;")?;
    let name = text(entry, "Ljava/util/zip/ZipEntry;")?;
    let archive = call.vm().read_guest_file_bytes(&path).ok()?;
    Some(verify_entry(&archive, &name))
}

fn signer_chains(call: &FrameworkCall<'_>) -> Option<Vec<Vec<Vec<u8>>>> {
    match verified(call, call.arg(1)?, call.arg(2)?)? {
        Ok(JarVerification::Signed(chains)) => Some(chains),
        Ok(JarVerification::Unsigned) | Err(_) => None,
    }
}

fn certificates(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let certificates = signer_chains(call).map_or(DexValue::Null, |chains| {
        let chain: Vec<Vec<u8>> = chains.into_iter().flatten().collect();
        certificate_array(call, CERTIFICATE_ARRAY, &chain)
    });
    Ok(Some(DexExecutionResult::Value(certificates)))
}

fn code_signers(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some(chains) = signer_chains(call) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let signers = chains
        .iter()
        .map(|chain| new_code_signer(call, chain))
        .collect::<Result<_>>()?;
    let array = "[Ljava/security/CodeSigner;".to_owned();
    Ok(Some(DexExecutionResult::Value(
        call.vm().allocate_filled_array(array, signers),
    )))
}

fn verifier_stream(call: &mut FrameworkCall<'_>) -> HandlerResult {
    let Some([stream, _, entry, source, _]) = call.args() else {
        return Ok(None);
    };
    let owner = field(JAR_FILE_ENTRY, "this$0", "Ljava/util/jar/JarFile;");
    let Some(outcome) = call
        .read_field(entry, &owner)
        .and_then(|jar| verified(call, &jar, entry))
    else {
        return Ok(None);
    };
    if let Err(detail) = outcome {
        let exception = "Ljava/lang/SecurityException;";
        return Ok(Some(errors::throw(call, exception, &detail)));
    }
    call.vm().construct_java_object(
        "Ljava/io/FilterInputStream;",
        stream,
        &["Ljava/io/InputStream;"],
        std::slice::from_ref(source),
        call.depth(),
    )?;
    Ok(Some(DexExecutionResult::Void))
}
