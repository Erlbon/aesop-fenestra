use std::rc::Rc;

use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
use crate::framework::java::io::impls::file_path_from_value;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: libcore RandomAccessFile.java#RandomAccessFile, getChannel, close
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/io/RandomAccessFile;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/io/Closeable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/io/File;Ljava/lang/String;)V",
            handler: init,
        },
        MethodSpec {
            name: "getChannel",
            proto: "()Ljava/nio/channels/FileChannel;",
            handler: get_channel,
        },
        MethodSpec {
            name: "close",
            proto: "()V",
            handler: close,
        },
    ],
}];

fn path_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/io/RandomAccessFile;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "path".to_owned(),
    }
}

fn init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [receiver, file, DexValue::String(mode)] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    let Some(path) = file_path_from_value(call.vm(), file) else {
        return Ok(None);
    };
    let lookup = DexInvocation {
        arguments: smallvec::smallvec![file.clone()],
        ..invocation.clone()
    };
    let path = DexValue::String(Rc::from(path));
    let receiver = receiver.clone();
    if mode.starts_with("rw") {
        call.vm().file_create_new_file(&lookup);
    }
    if call.vm().file_can_access(&lookup, false) != Some(1) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/io/FileNotFoundException;"),
        )));
    }
    call.write_field(&receiver, &path_field(), path);
    Ok(Some(DexExecutionResult::Void))
}

fn get_channel(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([receiver]) = call.args() else {
        return Ok(None);
    };
    Ok(match call.read_field(receiver, &path_field()) {
        Some(DexValue::String(path)) => Some(DexExecutionResult::Value(DexValue::Reference(
            Rc::from(format!("Ljava/nio/channels/FileChannel;:{path}")),
        ))),
        _ => None,
    })
}

fn close(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}
