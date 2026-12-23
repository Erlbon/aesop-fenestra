use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::external_storage::GUEST_PRIMARY_EXTERNAL_ROOT;
use crate::framework::{FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_PUBLIC};

// cite: frameworks-base Environment.java#getDataDirectory, getExternalStorageDirectory, getExternalStoragePublicDirectory
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Landroid/os/Environment;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &[],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    static_fields: &[],
    instance_fields: &[],
    methods: &[
        MethodSpec {
            name: "getDataDirectory",
            proto: "()Ljava/io/File;",
            handler: data_directory,
        },
        MethodSpec {
            name: "getExternalStorageDirectory",
            proto: "()Ljava/io/File;",
            handler: external_storage_directory,
        },
        MethodSpec {
            name: "getExternalStoragePublicDirectory",
            proto: "(Ljava/lang/String;)Ljava/io/File;",
            handler: external_storage_public_directory,
        },
    ],
}];

fn file(path: &str) -> Option<DexExecutionResult> {
    Some(DexExecutionResult::Value(DexValue::Reference(Rc::from(
        format!("Ljava/io/File;:{path}"),
    ))))
}

fn data_directory(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(file("/data"))
}

fn external_storage_directory(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(file(GUEST_PRIMARY_EXTERNAL_ROOT))
}

fn external_storage_public_directory(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(DexValue::String(kind)) = call.arg(0) else {
        return Ok(None);
    };
    Ok(file(&format!("{GUEST_PRIMARY_EXTERNAL_ROOT}/{kind}")))
}
