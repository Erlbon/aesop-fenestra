use crate::dex::DexFieldId;
use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::impls::file_path_from_value;
use crate::framework::java::io::io_bridge::{O_APPEND, O_CREAT, O_TRUNC};
use crate::framework::state::OpenFile;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};
use crate::native_library::files;

const CLASS: &str = "Landroid/os/ParcelFileDescriptor;";

// cite: frameworks-base ParcelFileDescriptor.java#ParcelFileDescriptor
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: CLASS,
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/io/Closeable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        // cite: frameworks-base ParcelFileDescriptor.java#open
        MethodSpec {
            name: "open",
            proto: "(Ljava/io/File;I)Landroid/os/ParcelFileDescriptor;",
            handler: open,
        },
        // cite: frameworks-base ParcelFileDescriptor.java#getFd
        MethodSpec {
            name: "getFd",
            proto: "()I",
            handler: get_fd,
        },
        // cite: frameworks-base ParcelFileDescriptor.java#close
        MethodSpec {
            name: "close",
            proto: "()V",
            handler: close,
        },
    ],
}];

// cite: frameworks-base FileUtils.java#translateModePfdToPosix
fn posix_flags(mode: i32) -> i32 {
    const MODE_WRITE_ONLY: i32 = 0x2000_0000;
    const MODE_READ_WRITE: i32 = 0x3000_0000;
    const MODE_CREATE: i32 = 0x0800_0000;
    const MODE_TRUNCATE: i32 = 0x0400_0000;
    const MODE_APPEND: i32 = 0x0200_0000;
    let mut flags = match mode & MODE_READ_WRITE {
        MODE_READ_WRITE => 2,
        MODE_WRITE_ONLY => 1,
        _ => 0,
    };
    for (bit, flag) in [
        (MODE_CREATE, O_CREAT),
        (MODE_TRUNCATE, O_TRUNC),
        (MODE_APPEND, O_APPEND),
    ] {
        if mode & bit != 0 {
            flags |= flag;
        }
    }
    flags
}

fn descriptor_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: CLASS.to_owned(),
        type_descriptor: "I".to_owned(),
        name: "fd".to_owned(),
    }
}

fn open(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let (Some(file), Some(DexValue::Int(mode))) = (call.arg(0).cloned(), call.arg(1).cloned())
    else {
        return Ok(None);
    };
    let Some(path) = file_path_from_value(call.vm(), &file) else {
        return Ok(None);
    };
    let file = match call.vm().open_guest_file(&path, posix_flags(mode)) {
        Ok(OpenFile::Stored(file)) => file,
        Ok(_) => return Ok(None),
        Err(exception) => return Ok(Some(DexExecutionResult::Throw(exception))),
    };
    let descriptor = call.alloc_object(CLASS);
    call.vm().write_stored_instance_field(
        &descriptor,
        &descriptor_field(),
        DexValue::Int(files::add(file)),
    );
    Ok(Some(DexExecutionResult::Value(descriptor)))
}

fn get_fd(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(
        match call
            .vm()
            .read_stored_instance_field(&receiver, &descriptor_field())
        {
            Some(DexValue::Int(descriptor)) if descriptor >= 0 => {
                Some(DexExecutionResult::Value(DexValue::Int(descriptor)))
            }
            _ => Some(DexExecutionResult::Throw(
                call.alloc_object("Ljava/lang/IllegalStateException;"),
            )),
        },
    )
}

fn close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(receiver) = call.arg(0).cloned() else {
        return Ok(None);
    };
    if let Some(DexValue::Int(descriptor)) = call
        .vm()
        .read_stored_instance_field(&receiver, &descriptor_field())
    {
        files::close(descriptor);
        call.vm()
            .write_stored_instance_field(&receiver, &descriptor_field(), DexValue::Int(-1));
    }
    Ok(Some(DexExecutionResult::Void))
}
