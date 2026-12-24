use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::java::io::impls::file_path_from_value;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, StaticFieldSpec, StaticFieldValue, ACC_PUBLIC,
};

// cite: libcore File.java#File
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[FrameworkClassSpec {
    descriptor: "Ljava/io/File;",
    superclass: Some("Ljava/lang/Object;"),
    interfaces: &["Ljava/io/Serializable;", "Ljava/lang/Comparable;"],
    modifiers: ACC_PUBLIC,
    new_instance: None,
    enum_constants: &[],
    // cite: libcore File.java#separator, separatorChar, pathSeparator, pathSeparatorChar
    static_fields: &[
        StaticFieldSpec {
            name: "separator",
            type_descriptor: "Ljava/lang/String;",
            value: StaticFieldValue::Str("/"),
        },
        StaticFieldSpec {
            name: "separatorChar",
            type_descriptor: "C",
            value: StaticFieldValue::Int(47),
        },
        StaticFieldSpec {
            name: "pathSeparator",
            type_descriptor: "Ljava/lang/String;",
            value: StaticFieldValue::Str(":"),
        },
        StaticFieldSpec {
            name: "pathSeparatorChar",
            type_descriptor: "C",
            value: StaticFieldValue::Int(58),
        },
    ],
    instance_fields: &[],
    methods: &[
        // cite: libcore File.java#File
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/io/File;Ljava/lang/String;)V",
            handler: init_parent_child,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/String;Ljava/lang/String;)V",
            handler: init_parent_child,
        },
        MethodSpec {
            name: "<init>",
            proto: "(Ljava/lang/String;)V",
            handler: init_path,
        },
        // cite: libcore File.java#getParentFile, getName, getAbsoluteFile, getAbsolutePath, getCanonicalFile, getPath, toString
        MethodSpec {
            name: "getParentFile",
            proto: "()Ljava/io/File;",
            handler: get_parent_file,
        },
        MethodSpec {
            name: "getName",
            proto: "()Ljava/lang/String;",
            handler: get_name,
        },
        MethodSpec {
            name: "getAbsoluteFile",
            proto: "()Ljava/io/File;",
            handler: get_absolute_file,
        },
        MethodSpec {
            name: "getAbsolutePath",
            proto: "()Ljava/lang/String;",
            handler: get_absolute_path,
        },
        MethodSpec {
            name: "getCanonicalFile",
            proto: "()Ljava/io/File;",
            handler: get_canonical_file,
        },
        // cite: libcore File.java#getCanonicalPath
        MethodSpec {
            name: "getCanonicalPath",
            proto: "()Ljava/lang/String;",
            handler: get_canonical_path,
        },
        MethodSpec {
            name: "getPath",
            proto: "()Ljava/lang/String;",
            handler: get_path,
        },
        MethodSpec {
            name: "toString",
            proto: "()Ljava/lang/String;",
            handler: get_path,
        },
        // cite: libcore File.java#mkdir, mkdirs, isDirectory, isFile, isHidden, exists
        MethodSpec {
            name: "mkdir",
            proto: "()Z",
            handler: mkdir,
        },
        MethodSpec {
            name: "mkdirs",
            proto: "()Z",
            handler: mkdirs,
        },
        MethodSpec {
            name: "isDirectory",
            proto: "()Z",
            handler: is_directory,
        },
        MethodSpec {
            name: "isFile",
            proto: "()Z",
            handler: is_file,
        },
        MethodSpec {
            name: "isHidden",
            proto: "()Z",
            handler: is_hidden,
        },
        MethodSpec {
            name: "exists",
            proto: "()Z",
            handler: exists,
        },
        // cite: libcore File.java#listFiles, lastModified, length, delete, createNewFile, renameTo, canRead, canWrite
        MethodSpec {
            name: "list",
            proto: "()[Ljava/lang/String;",
            handler: list_names,
        },
        MethodSpec {
            name: "listFiles",
            proto: "()[Ljava/io/File;",
            handler: list_files,
        },
        MethodSpec {
            name: "listFiles",
            proto: "(Ljava/io/FileFilter;)[Ljava/io/File;",
            handler: list_files_with_filter,
        },
        MethodSpec {
            name: "list",
            proto: "(Ljava/io/FilenameFilter;)[Ljava/lang/String;",
            handler: list_names_with_name_filter,
        },
        MethodSpec {
            name: "listFiles",
            proto: "(Ljava/io/FilenameFilter;)[Ljava/io/File;",
            handler: list_files_with_name_filter,
        },
        MethodSpec {
            name: "lastModified",
            proto: "()J",
            handler: last_modified,
        },
        MethodSpec {
            name: "length",
            proto: "()J",
            handler: length,
        },
        MethodSpec {
            name: "delete",
            proto: "()Z",
            handler: delete,
        },
        // cite: libcore File.java#isInvalid
        MethodSpec {
            name: "isInvalid",
            proto: "()Z",
            handler: |call| {
                let path = call
                    .arg(0)
                    .and_then(|file| file_path_from_value(call.vm(), file));
                Ok(path.map(|path| DexExecutionResult::Int(i32::from(path.contains('\0')))))
            },
        },
        // cite: libcore File.java#deleteOnExit
        MethodSpec {
            name: "deleteOnExit",
            proto: "()V",
            handler: |_| Ok(Some(DexExecutionResult::Void)),
        },
        MethodSpec {
            name: "createNewFile",
            proto: "()Z",
            handler: create_new_file,
        },
        // cite: libcore File.java#createTempFile
        MethodSpec {
            name: "createTempFile",
            proto: "(Ljava/lang/String;Ljava/lang/String;Ljava/io/File;)Ljava/io/File;",
            handler: create_temp_file,
        },
        // cite: libcore File.java#toPath
        MethodSpec {
            name: "toPath",
            proto: "()Ljava/nio/file/Path;",
            handler: to_path,
        },
        MethodSpec {
            name: "renameTo",
            proto: "(Ljava/io/File;)Z",
            handler: rename_to,
        },
        MethodSpec {
            name: "canRead",
            proto: "()Z",
            handler: can_read,
        },
        MethodSpec {
            name: "canWrite",
            proto: "()Z",
            handler: can_write,
        },
    ],
}];

fn init_parent_child(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_file_from_parent_and_child(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn init_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .initialize_file_from_path(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_parent_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_get_parent_file(invocation)
        .map(DexExecutionResult::Value))
}

fn get_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_get_name(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn get_absolute_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_get_absolute_file(invocation)
        .map(DexExecutionResult::Value))
}

fn get_absolute_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_get_absolute_path(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn get_canonical_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().file_get_canonical_file(invocation))
}

// cite: libcore File.java#getCanonicalPath
fn get_canonical_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(match get_canonical_file(call)? {
        Some(DexExecutionResult::Value(file)) => file_path_from_value(call.vm(), &file)
            .map(|path| DexExecutionResult::Value(DexValue::String(Rc::from(path)))),
        result => result,
    })
}

fn get_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_get_path(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::String(Rc::from(value)))))
}

fn mkdir(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_mkdir(invocation)
        .map(DexExecutionResult::Int))
}

fn mkdirs(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_mkdirs(invocation)
        .map(DexExecutionResult::Int))
}

fn is_directory(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_is_directory(invocation)
        .map(DexExecutionResult::Int))
}

fn is_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_is_file(invocation)
        .map(DexExecutionResult::Int))
}

fn is_hidden(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_is_hidden(invocation)
        .map(DexExecutionResult::Int))
}

fn exists(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_exists(invocation)
        .map(DexExecutionResult::Int))
}

fn list_files(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_list_files(invocation)
        .map(DexExecutionResult::Value))
}

fn list_names(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_list_names(invocation)
        .map(DexExecutionResult::Value))
}

fn list_names_with_name_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    list_with_name_filter(call, false)
}

fn list_files_with_name_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    list_with_name_filter(call, true)
}

fn list_with_name_filter(
    call: &mut FrameworkCall<'_>,
    as_files: bool,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let value = call
        .vm()
        .file_list_with_name_filter(invocation, call.depth(), as_files)?;
    Ok(Some(DexExecutionResult::Value(value)))
}

fn list_files_with_filter(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let value = call
        .vm()
        .file_list_files_with_filter(invocation, call.depth())?;
    Ok(Some(DexExecutionResult::Value(value)))
}

fn last_modified(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_last_modified(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn length(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_length(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn delete(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_delete(invocation)
        .map(DexExecutionResult::Int))
}

fn create_new_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_create_new_file(invocation)
        .map(DexExecutionResult::Int))
}

fn create_temp_file(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    let Some(outcome) = call.vm().file_create_temp_file(invocation) else {
        return Ok(None);
    };
    match outcome {
        Ok(file) => Ok(Some(DexExecutionResult::Value(file))),
        Err((exception_descriptor, detail)) => {
            let exception = call.alloc_object(exception_descriptor);
            let detail_field =
                crate::framework::java::lang::core_impl::throwable_detail_message_field();
            call.vm().write_stored_instance_field(
                &exception,
                &detail_field,
                DexValue::String(Rc::from(detail)),
            );
            Ok(Some(DexExecutionResult::Throw(exception)))
        }
    }
}

fn to_path(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(file) = call.arg(0).cloned() else {
        return Ok(None);
    };
    Ok(
        crate::framework::java::io::nio_path::path_of_file(call.vm(), &file)
            .map(DexExecutionResult::Value),
    )
}

fn rename_to(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_rename_to(invocation)
        .map(DexExecutionResult::Int))
}

fn can_read(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_can_access(invocation, false)
        .map(DexExecutionResult::Int))
}

fn can_write(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .file_can_access(invocation, true)
        .map(DexExecutionResult::Int))
}
