use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::external_storage::ExternalStorageAccess;
use crate::framework::java::io::impls::file_path_from_value;
use crate::framework::vm::FrameworkVm;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: libcore Path.java#Path
// cite: libcore Files.java#move, createDirectories
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Ljava/nio/file/Path;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Ljava/nio/file/Files;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "move",
                proto: "(Ljava/nio/file/Path;Ljava/nio/file/Path;[Ljava/nio/file/CopyOption;)Ljava/nio/file/Path;",
                handler: files_move,
            },
            MethodSpec {
                name: "createDirectories",
                proto: "(Ljava/nio/file/Path;[Ljava/nio/file/attribute/FileAttribute;)Ljava/nio/file/Path;",
                handler: files_create_directories,
            },
        ],
    },
];

// cite: libcore Files.java#createDirectories
fn files_create_directories(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([directory, _attributes]) = call.args() else {
        return Ok(None);
    };
    let Some(path) = guest_path(directory) else {
        return Ok(None);
    };
    let created = call
        .vm()
        .resolved_guest_path(path, ExternalStorageAccess::Write)
        .is_some_and(|path| path.mkdir_all().is_ok());
    Ok(Some(if created {
        DexExecutionResult::Value(directory.clone())
    } else {
        DexExecutionResult::Throw(call.alloc_object("Ljava/io/IOException;"))
    }))
}

pub(crate) fn path_of_file(program: &dyn FrameworkVm, file: &DexValue) -> Option<DexValue> {
    let path = file_path_from_value(program, file)?;
    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/nio/file/Path;:{path}"
    ))))
}

fn guest_path(path: &DexValue) -> Option<&str> {
    match path {
        DexValue::Reference(reference) => reference.strip_prefix("Ljava/nio/file/Path;:"),
        _ => None,
    }
}

// cite: libcore Files.java#move
fn files_move(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some([source, target, _options]) = call.args() else {
        return Ok(None);
    };
    let (Some(from), Some(to)) = (guest_path(source), guest_path(target)) else {
        return Ok(None);
    };
    Ok(Some(if call.vm().rename_guest_file(from, to) {
        DexExecutionResult::Value(target.clone())
    } else {
        DexExecutionResult::Throw(call.alloc_object("Ljava/io/IOException;"))
    }))
}
