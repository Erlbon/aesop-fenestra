use std::collections::BTreeSet;
use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::streams::{byte_array_input_stream, BUFFERED_INPUT};
use crate::framework::state::{AssetFdState, InputStreamState};
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_FINAL,
    ACC_PUBLIC,
};

// cite: frameworks-base AssetManager.java#AssetManager, ACCESS_UNKNOWN, ACCESS_RANDOM, ACCESS_STREAMING, ACCESS_BUFFER, open, openFd, list, close
// cite: frameworks-base AssetFileDescriptor.java#AssetFileDescriptor, getStartOffset, getLength, getDeclaredLength, getFileDescriptor, createInputStream, close
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/AssetManager;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/AutoCloseable;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            StaticFieldSpec {
                name: "ACCESS_UNKNOWN",
                type_descriptor: "I",
                value: StaticFieldValue::Int(0),
            },
            StaticFieldSpec {
                name: "ACCESS_RANDOM",
                type_descriptor: "I",
                value: StaticFieldValue::Int(1),
            },
            StaticFieldSpec {
                name: "ACCESS_STREAMING",
                type_descriptor: "I",
                value: StaticFieldValue::Int(2),
            },
            StaticFieldSpec {
                name: "ACCESS_BUFFER",
                type_descriptor: "I",
                value: StaticFieldValue::Int(3),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AssetManager.java#open
            MethodSpec {
                name: "open",
                proto: "(Ljava/lang/String;)Ljava/io/InputStream;",
                handler: asset_manager_open,
            },
            MethodSpec {
                name: "open",
                proto: "(Ljava/lang/String;I)Ljava/io/InputStream;",
                handler: asset_manager_open,
            },
            // cite: frameworks-base AssetManager.java#openFd
            MethodSpec {
                name: "openFd",
                proto: "(Ljava/lang/String;)Landroid/content/res/AssetFileDescriptor;",
                handler: asset_manager_open_fd,
            },
            // cite: frameworks-base AssetManager.java#list
            MethodSpec {
                name: "list",
                proto: "(Ljava/lang/String;)[Ljava/lang/String;",
                handler: asset_manager_list,
            },
            // cite: frameworks-base AssetManager.java#close
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: noop_void,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/AssetFileDescriptor;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/os/Parcelable;", "Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[
            // cite: frameworks-base AssetFileDescriptor.java#UNKNOWN_LENGTH
            StaticFieldSpec {
                name: "UNKNOWN_LENGTH",
                type_descriptor: "J",
                value: StaticFieldValue::Long(-1),
            },
        ],
        instance_fields: &[],
        methods: &[
            // cite: frameworks-base AssetFileDescriptor.java#getStartOffset, getLength, getDeclaredLength, getFileDescriptor, createInputStream, close
            MethodSpec {
                name: "getStartOffset",
                proto: "()J",
                handler: asset_fd_get_start_offset,
            },
            MethodSpec {
                name: "getLength",
                proto: "()J",
                handler: asset_fd_get_length,
            },
            MethodSpec {
                name: "getDeclaredLength",
                proto: "()J",
                handler: asset_fd_get_length,
            },
            MethodSpec {
                name: "getFileDescriptor",
                proto: "()Ljava/io/FileDescriptor;",
                handler: asset_fd_get_file_descriptor,
            },
            MethodSpec {
                name: "createInputStream",
                proto: "()Ljava/io/FileInputStream;",
                handler: asset_fd_create_input_stream,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: asset_fd_close,
            },
        ],
    },
    // cite: frameworks-base AssetFileDescriptor.java#AutoCloseInputStream
    FrameworkClassSpec {
        descriptor: "Landroid/content/res/AssetFileDescriptor$AutoCloseInputStream;",
        superclass: Some("Ljava/io/FileInputStream;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: BUFFERED_INPUT,
    },
];

fn noop_void(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn normalize_apk_asset_path(relative: &str) -> String {
    let trimmed = relative.trim_start_matches('/');
    if trimmed.is_empty() {
        "assets".to_owned()
    } else {
        format!("assets/{trimmed}")
    }
}

fn throw_file_not_found(call: &FrameworkCall<'_>, path: &str) -> DexExecutionResult {
    let ex = call.alloc_object("Ljava/io/FileNotFoundException;");
    let detail_field = DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    };
    call.vm()
        .write_stored_instance_field(&ex, &detail_field, DexValue::String(Rc::from(path)));
    DexExecutionResult::Throw(ex)
}

// cite: frameworks-base AssetManager.java#open
fn asset_manager_open(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(path_arg) = call.arg(1) else {
        return Ok(None);
    };
    let Some(relative_path) = call.vm().string_text(path_arg) else {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let apk_path = normalize_apk_asset_path(&relative_path);
    let Some(apk) = call.vm().cached_apk() else {
        return Ok(Some(throw_file_not_found(call, &relative_path)));
    };
    let bytes = match apk.read_optional_file(&apk_path)? {
        Some(bytes) => bytes.to_vec(),
        None => return Ok(Some(throw_file_not_found(call, &relative_path))),
    };
    Ok(Some(DexExecutionResult::Value(byte_array_input_stream(
        call, &bytes,
    )?)))
}

pub(crate) fn allocate_asset_fd(
    call: &mut FrameworkCall<'_>,
    asset_path: String,
    bytes: std::sync::Arc<[u8]>,
) -> DexValue {
    let afd = call.alloc_object("Landroid/content/res/AssetFileDescriptor;");
    let key = call.value_identity_key(&afd);
    call.resources_mut().asset_fds.insert(
        key,
        AssetFdState {
            asset_path,
            bytes,
            closed: false,
        },
    );
    afd
}

// cite: frameworks-base AssetManager.java#openFd
fn asset_manager_open_fd(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(path_arg) = call.arg(1) else {
        return Ok(None);
    };
    let Some(relative_path) = call.vm().string_text(path_arg) else {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let apk_path = normalize_apk_asset_path(&relative_path);
    let Some(apk) = call.vm().cached_apk() else {
        return Ok(Some(throw_file_not_found(call, &relative_path)));
    };
    let bytes = match apk.read_optional_file(&apk_path)? {
        Some(bytes) => bytes,
        None => return Ok(Some(throw_file_not_found(call, &relative_path))),
    };
    let afd = allocate_asset_fd(call, relative_path, bytes);
    Ok(Some(DexExecutionResult::Value(afd)))
}

// cite: frameworks-base AssetManager.java#list
fn asset_manager_list(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(path_arg) = call.arg(1) else {
        return Ok(None);
    };
    let Some(relative_dir) = call.vm().string_text(path_arg) else {
        let ex = call.alloc_object("Ljava/lang/NullPointerException;");
        return Ok(Some(DexExecutionResult::Throw(ex)));
    };
    let prefix = {
        let trimmed = relative_dir.trim_matches('/');
        if trimmed.is_empty() {
            "assets/".to_owned()
        } else {
            format!("assets/{trimmed}/")
        }
    };
    let mut children = BTreeSet::new();
    if let Some(apk) = call.vm().cached_apk() {
        for entry in apk.list_entries()? {
            if let Some(rest) = entry.strip_prefix(&prefix) {
                let first = rest.split('/').next().unwrap_or("");
                if !first.is_empty() {
                    children.insert(first.to_owned());
                }
            }
        }
    }
    let elements: Vec<DexValue> = children
        .into_iter()
        .map(|name| DexValue::String(Rc::from(name)))
        .collect();
    Ok(Some(DexExecutionResult::Value(
        call.alloc_filled_array("[Ljava/lang/String;", elements),
    )))
}

// cite: frameworks-base AssetFileDescriptor.java#getStartOffset
fn asset_fd_get_start_offset(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Value(DexValue::Long(0))))
}

// cite: frameworks-base AssetFileDescriptor.java#getLength, getDeclaredLength
fn asset_fd_get_length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let len = call
        .resources()
        .asset_fds
        .get(&key)
        .map(|fd| fd.bytes.len() as i64)
        .unwrap_or(-1);
    Ok(Some(DexExecutionResult::Value(DexValue::Long(len))))
}

// cite: frameworks-base AssetFileDescriptor.java#getFileDescriptor
fn asset_fd_get_file_descriptor(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let fd = call.alloc_object("Ljava/io/FileDescriptor;");
    if let Some(receiver) = call.arg(0) {
        let afd_key = call.value_identity_key(receiver);
        let state = call.resources().asset_fds.get(&afd_key).cloned();
        if let Some(state) = state {
            let fd_key = call.value_identity_key(&fd);
            call.resources_mut().file_descriptors.insert(fd_key, state);
        }
    }
    Ok(Some(DexExecutionResult::Value(fd)))
}

// cite: frameworks-base AssetFileDescriptor.java#createInputStream
fn asset_fd_create_input_stream(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    let bytes = call
        .resources()
        .asset_fds
        .get(&key)
        .map(|fd| fd.bytes.to_vec())
        .unwrap_or_default();
    let stream =
        call.alloc_object("Landroid/content/res/AssetFileDescriptor$AutoCloseInputStream;");
    let stream_key = call.value_identity_key(&stream);
    call.io_net_mut()
        .input_stream_values
        .insert(stream_key, InputStreamState::from_bytes(bytes));
    Ok(Some(DexExecutionResult::Value(stream)))
}

// cite: frameworks-base AssetFileDescriptor.java#close
fn asset_fd_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0) else {
        return Ok(None);
    };
    let key = call.value_identity_key(receiver);
    if let Some(fd) = call.resources_mut().asset_fds.get_mut(&key) {
        fd.closed = true;
    }
    Ok(Some(DexExecutionResult::Void))
}
