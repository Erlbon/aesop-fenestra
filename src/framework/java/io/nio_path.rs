use crate::dex_interpreter::{DexExecutionResult, DexInvocation, DexValue};
use crate::error::Result;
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
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [directory, _attributes] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    let Some(file) = file_of_path(directory) else {
        return Ok(None);
    };
    let directory = directory.clone();
    let lookup = DexInvocation {
        arguments: smallvec::smallvec![file],
        ..invocation.clone()
    };
    let created = call.vm().file_mkdirs(&lookup) == Some(1)
        || call.vm().file_is_directory(&lookup) == Some(1);
    Ok(Some(if created {
        DexExecutionResult::Value(directory)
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

fn file_of_path(path: &DexValue) -> Option<DexValue> {
    let DexValue::Reference(reference) = path else {
        return None;
    };
    let path = reference.strip_prefix("Ljava/nio/file/Path;:")?;
    Some(DexValue::Reference(std::rc::Rc::from(format!(
        "Ljava/io/File;:{path}"
    ))))
}

// cite: libcore Files.java#move
fn files_move(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let [source, target, _options] = invocation.arguments.as_slice() else {
        return Ok(None);
    };
    let (Some(from), Some(to)) = (file_of_path(source), file_of_path(target)) else {
        return Ok(None);
    };
    let target = target.clone();
    let rename = DexInvocation {
        arguments: smallvec::smallvec![from, to],
        ..invocation.clone()
    };
    Ok(Some(match call.vm().file_rename_to(&rename) {
        Some(1) => DexExecutionResult::Value(target),
        _ => DexExecutionResult::Throw(call.alloc_object("Ljava/io/IOException;")),
    }))
}
