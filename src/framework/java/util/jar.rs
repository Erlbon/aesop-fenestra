use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::impls::file_path_from_value;
use crate::framework::java::lang::throwable::THROWABLE_INIT_METHODS;
use crate::framework::java::net::errors;
use crate::framework::java::security::cert::{certificate_array, CERTIFICATE_ARRAY};
use crate::framework::java::security::code_signer::new_code_signer;
use crate::framework::javax::net::ssl::values::{field, string_value, text_of};
use crate::framework::state::InputStreamState;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};
use crate::jar_signature::{
    manifest_section_text, section_attribute, section_attribute_names, verify_entry,
    JarVerification,
};

const ZIP_EXCEPTION: &str = "Ljava/util/zip/ZipException;";
const ZIP_ENTRY: &str = "Ljava/util/zip/ZipEntry;";
const JAR_ENTRY: &str = "Ljava/util/jar/JarEntry;";
const ATTRIBUTES: &str = "Ljava/util/jar/Attributes;";
const ATTRIBUTES_NAME: &str = "Ljava/util/jar/Attributes$Name;";
const ZIP_FILE: &str = "Ljava/util/zip/ZipFile;";
const JAR_FILE: &str = "Ljava/util/jar/JarFile;";
const SECURITY_EXCEPTION: &str = "Ljava/lang/SecurityException;";
const CODE_SIGNER_ARRAY: &str = "[Ljava/security/CodeSigner;";

const ARCHIVE_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "getEntry",
        proto: "(Ljava/lang/String;)Ljava/util/zip/ZipEntry;",
        handler: archive_get_entry,
    },
    MethodSpec {
        name: "getInputStream",
        proto: "(Ljava/util/zip/ZipEntry;)Ljava/io/InputStream;",
        handler: archive_get_input_stream,
    },
    MethodSpec {
        name: "close",
        proto: "()V",
        handler: archive_close,
    },
];

// cite: libcore ZipFile.java#getEntry, getInputStream, close
// cite: libcore JarFile.java#JarFile, getEntry, getJarEntry, getInputStream
// cite: libcore ZipEntry.java#getName, getSize, getCompressedSize, isDirectory
// cite: libcore JarEntry.java#getCertificates, getCodeSigners
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: ZIP_EXCEPTION,
        superclass: Some("Ljava/io/IOException;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: THROWABLE_INIT_METHODS,
    },
    FrameworkClassSpec {
        descriptor: ZIP_ENTRY,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/Cloneable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getName",
                proto: "()Ljava/lang/String;",
                handler: entry_get_name,
            },
            MethodSpec {
                name: "getSize",
                proto: "()J",
                handler: entry_get_size,
            },
            MethodSpec {
                name: "getCompressedSize",
                proto: "()J",
                handler: entry_get_compressed_size,
            },
            MethodSpec {
                name: "isDirectory",
                proto: "()Z",
                handler: entry_is_directory,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: JAR_ENTRY,
        superclass: Some(ZIP_ENTRY),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getCodeSigners",
                proto: "()[Ljava/security/CodeSigner;",
                handler: jar_entry_get_code_signers,
            },
            MethodSpec {
                name: "getCertificates",
                proto: "()[Ljava/security/cert/Certificate;",
                handler: jar_entry_get_certificates,
            },
            MethodSpec {
                name: "getAttributes",
                proto: "()Ljava/util/jar/Attributes;",
                handler: jar_entry_get_attributes,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: ATTRIBUTES,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getValue",
                proto: "(Ljava/lang/String;)Ljava/lang/String;",
                handler: attributes_get_value,
            },
            MethodSpec {
                name: "keySet",
                proto: "()Ljava/util/Set;",
                handler: attributes_key_set,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: ATTRIBUTES_NAME,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "toString",
            proto: "()Ljava/lang/String;",
            handler: attributes_name_to_string,
        }],
    },
    FrameworkClassSpec {
        descriptor: ZIP_FILE,
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: ARCHIVE_METHODS,
    },
    FrameworkClassSpec {
        descriptor: JAR_FILE,
        superclass: Some(ZIP_FILE),
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Ljava/io/File;Z)V",
                handler: jar_file_init,
            },
            MethodSpec {
                name: "getEntry",
                proto: "(Ljava/lang/String;)Ljava/util/zip/ZipEntry;",
                handler: archive_get_entry,
            },
            MethodSpec {
                name: "getJarEntry",
                proto: "(Ljava/lang/String;)Ljava/util/jar/JarEntry;",
                handler: archive_get_entry,
            },
            MethodSpec {
                name: "getInputStream",
                proto: "(Ljava/util/zip/ZipEntry;)Ljava/io/InputStream;",
                handler: archive_get_input_stream,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: archive_close,
            },
        ],
    },
];

struct Archive {
    path: String,
    verify: bool,
    bytes: Vec<u8>,
}

fn archive_field(name: &str, type_descriptor: &str) -> DexFieldId {
    field(JAR_FILE, name, type_descriptor)
}

fn entry_field(name: &str, type_descriptor: &str) -> DexFieldId {
    field(ZIP_ENTRY, name, type_descriptor)
}

fn jar_file_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(file), Some(DexValue::Int(verify))) =
        (call.arg(0), call.arg(1), call.arg(2))
    else {
        return Ok(None);
    };
    let Some(path) = file_path_from_value(call.vm(), file) else {
        return Ok(None);
    };
    let bytes = match call.vm().read_guest_file_bytes(&path) {
        Ok(bytes) => bytes,
        Err(exception) => return Ok(Some(DexExecutionResult::Throw(exception))),
    };
    if let Err(error) = ZipArchive::new(Cursor::new(bytes.as_slice())) {
        return Ok(Some(errors::throw(
            call,
            ZIP_EXCEPTION,
            &format!("{path}: {error}"),
        )));
    }
    let verify = DexValue::Int(*verify);
    let written = call.write_field(
        receiver,
        &archive_field("path", "Ljava/lang/String;"),
        string_value(&path),
    ) && call.write_field(receiver, &archive_field("verify", "Z"), verify);
    Ok(written.then_some(DexExecutionResult::Void))
}

fn read_archive(
    call: &FrameworkCall<'_>,
    owner: &DexValue,
    class: &str,
) -> std::result::Result<Archive, DexExecutionResult> {
    let path = call
        .read_field(owner, &field(class, "path", "Ljava/lang/String;"))
        .and_then(|value| text_of(call, &value))
        .ok_or_else(|| {
            errors::throw(call, "Ljava/lang/IllegalStateException;", "zip file closed")
        })?;
    let verify = matches!(
        call.read_field(owner, &field(class, "verify", "Z")),
        Some(DexValue::Int(flag)) if flag != 0
    );
    let bytes = call
        .vm()
        .read_guest_file_bytes(&path)
        .map_err(DexExecutionResult::Throw)?;
    Ok(Archive {
        path,
        verify,
        bytes,
    })
}

fn archive_get_entry(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(name_value)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(name) = text_of(call, name_value) else {
        let exception = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(exception)));
    };
    let archive = match read_archive(call, receiver, JAR_FILE) {
        Ok(archive) => archive,
        Err(exception) => return Ok(Some(exception)),
    };
    let mut zip = match ZipArchive::new(Cursor::new(archive.bytes.as_slice())) {
        Ok(zip) => zip,
        Err(error) => {
            return Ok(Some(errors::throw(call, ZIP_EXCEPTION, &error.to_string())));
        }
    };
    let Ok(member) = zip.by_name(&name) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let entry = call.alloc_object(JAR_ENTRY);
    let written = call.write_field(
        &entry,
        &entry_field("name", "Ljava/lang/String;"),
        string_value(&name),
    ) && call.write_field(
        &entry,
        &entry_field("size", "J"),
        DexValue::Long(member.size() as i64),
    ) && call.write_field(
        &entry,
        &entry_field("compressedSize", "J"),
        DexValue::Long(member.compressed_size() as i64),
    ) && call.write_field(
        &entry,
        &entry_field("directory", "Z"),
        DexValue::Int(i32::from(member.is_dir())),
    ) && call.write_field(
        &entry,
        &entry_field("path", "Ljava/lang/String;"),
        string_value(&archive.path),
    ) && call.write_field(
        &entry,
        &entry_field("verify", "Z"),
        DexValue::Int(i32::from(archive.verify)),
    );
    Ok(written.then_some(DexExecutionResult::Value(entry)))
}

fn archive_get_input_stream(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(entry)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(name) = entry_name(call, entry) else {
        let exception = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(exception)));
    };
    let archive = match read_archive(call, receiver, JAR_FILE) {
        Ok(archive) => archive,
        Err(exception) => return Ok(Some(exception)),
    };
    if archive.verify {
        if let Err(detail) = verify_entry(&archive.bytes, &name) {
            return Ok(Some(errors::throw(call, SECURITY_EXCEPTION, &detail)));
        }
    }
    let mut zip = match ZipArchive::new(Cursor::new(archive.bytes.as_slice())) {
        Ok(zip) => zip,
        Err(error) => {
            return Ok(Some(errors::throw(call, ZIP_EXCEPTION, &error.to_string())));
        }
    };
    let mut member = match zip.by_name(&name) {
        Ok(member) => member,
        Err(_) => return Ok(Some(DexExecutionResult::Value(DexValue::Null))),
    };
    let mut bytes = Vec::new();
    if let Err(error) = member.read_to_end(&mut bytes) {
        return Ok(Some(errors::throw(
            call,
            ZIP_EXCEPTION,
            &format!("{name}: {error}"),
        )));
    }
    let stream = call.alloc_object("Ljava/io/ByteArrayInputStream;");
    let key = call.value_identity_key(&stream);
    call.io_net_mut()
        .input_stream_values
        .insert(key, InputStreamState::from_bytes(bytes));
    Ok(Some(DexExecutionResult::Value(stream)))
}

fn archive_close(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn entry_name(call: &FrameworkCall<'_>, entry: &DexValue) -> Option<String> {
    call.read_field(entry, &entry_field("name", "Ljava/lang/String;"))
        .and_then(|value| text_of(call, &value))
}

fn entry_get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &entry_field("name", "Ljava/lang/String;"))
        .map(DexExecutionResult::Value))
}

fn entry_get_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &entry_field("size", "J"))
        .map(DexExecutionResult::Value))
}

fn entry_get_compressed_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(receiver, &entry_field("compressedSize", "J"))
        .map(DexExecutionResult::Value))
}

fn entry_is_directory(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(
        match call.read_field(receiver, &entry_field("directory", "Z")) {
            Some(DexValue::Int(flag)) => Some(DexExecutionResult::Int(flag)),
            _ => None,
        },
    )
}

fn entry_signer_chains(call: &FrameworkCall<'_>, entry: &DexValue) -> Option<Vec<Vec<Vec<u8>>>> {
    let verify = matches!(
        call.read_field(entry, &entry_field("verify", "Z")),
        Some(DexValue::Int(flag)) if flag != 0
    );
    if !verify {
        return None;
    }
    let name = entry_name(call, entry)?;
    let path = call
        .read_field(entry, &entry_field("path", "Ljava/lang/String;"))
        .and_then(|value| text_of(call, &value))?;
    let bytes = call.vm().read_guest_file_bytes(&path).ok()?;
    match verify_entry(&bytes, &name) {
        Ok(JarVerification::Signed(chains)) => Some(chains),
        Ok(JarVerification::Unsigned) | Err(_) => None,
    }
}

fn jar_entry_get_attributes(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let (Some(name), Some(path)) = (
        entry_name(call, receiver),
        call.read_field(receiver, &entry_field("path", "Ljava/lang/String;"))
            .and_then(|value| text_of(call, &value)),
    ) else {
        return Ok(None);
    };
    let bytes = match call.vm().read_guest_file_bytes(&path) {
        Ok(bytes) => bytes,
        Err(exception) => return Ok(Some(DexExecutionResult::Throw(exception))),
    };
    let section = match manifest_section_text(&bytes, &name) {
        Ok(Some(section)) => section,
        Ok(None) => return Ok(Some(DexExecutionResult::Value(DexValue::Null))),
        Err(detail) => return Ok(Some(errors::throw(call, ZIP_EXCEPTION, &detail))),
    };
    let attributes = call.alloc_object(ATTRIBUTES);
    let written = call.write_field(
        &attributes,
        &field(ATTRIBUTES, "section", "Ljava/lang/String;"),
        string_value(&section),
    );
    Ok(written.then_some(DexExecutionResult::Value(attributes)))
}

fn attributes_get_value(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(receiver), Some(name_value)) = (call.arg(0), call.arg(1)) else {
        return Ok(None);
    };
    let Some(name) = text_of(call, name_value) else {
        let exception = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(exception)));
    };
    let Some(section) = call
        .read_field(
            receiver,
            &field(ATTRIBUTES, "section", "Ljava/lang/String;"),
        )
        .and_then(|value| text_of(call, &value))
    else {
        return Ok(None);
    };
    Ok(Some(DexExecutionResult::Value(
        section_attribute(&section, &name).map_or(DexValue::Null, |value| string_value(&value)),
    )))
}

fn attributes_key_set(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(section) = call
        .read_field(
            receiver,
            &field(ATTRIBUTES, "section", "Ljava/lang/String;"),
        )
        .and_then(|value| text_of(call, &value))
    else {
        return Ok(None);
    };
    let mut names = Vec::new();
    for text in section_attribute_names(&section) {
        let name = call.alloc_object(ATTRIBUTES_NAME);
        if !call.write_field(
            &name,
            &field(ATTRIBUTES_NAME, "name", "Ljava/lang/String;"),
            string_value(&text),
        ) {
            return Ok(None);
        }
        names.push(name);
    }
    let set = call.alloc_object("Ljava/util/LinkedHashSet;");
    let key = call.value_identity_key(&set);
    call.collections_mut().list_entries.insert(key, names);
    Ok(Some(DexExecutionResult::Value(set)))
}

fn attributes_name_to_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    Ok(call
        .read_field(
            receiver,
            &field(ATTRIBUTES_NAME, "name", "Ljava/lang/String;"),
        )
        .map(DexExecutionResult::Value))
}

fn jar_entry_get_code_signers(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(chains) = entry_signer_chains(call, receiver) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let signers = chains
        .iter()
        .map(|chain| new_code_signer(call, chain))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.vm()
            .allocate_filled_array(CODE_SIGNER_ARRAY.to_owned(), signers),
    )))
}

fn jar_entry_get_certificates(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let Some(chains) = entry_signer_chains(call, receiver) else {
        return Ok(Some(DexExecutionResult::Value(DexValue::Null)));
    };
    let certificates: Vec<Vec<u8>> = chains.into_iter().flatten().collect();
    Ok(Some(DexExecutionResult::Value(certificate_array(
        call,
        CERTIFICATE_ARRAY,
        &certificates,
    ))))
}
