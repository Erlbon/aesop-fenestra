use std::rc::Rc;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, FrameworkNewInstanceKind, MethodSpec, ACC_ABSTRACT,
    ACC_FINAL, ACC_INTERFACE, ACC_PUBLIC,
};

// cite: frameworks-base Cursor.java#Cursor, getCount, getColumnCount, getColumnName, getColumnIndex, getColumnIndexOrThrow, close, getString, getInt, getLong, isNull, moveToFirst, moveToNext
// cite: frameworks-base CrossProcessCursor.java#CrossProcessCursor
// cite: frameworks-base AbstractCursor.java#AbstractCursor
// cite: frameworks-base AbstractWindowedCursor.java#AbstractWindowedCursor
// cite: frameworks-base DatabaseErrorHandler.java#DatabaseErrorHandler
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/database/Cursor;",
        superclass: None,
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "getColumnCount",
                proto: "()I",
                handler: get_column_count,
            },
            MethodSpec {
                name: "getColumnName",
                proto: "(I)Ljava/lang/String;",
                handler: get_column_name,
            },
            MethodSpec {
                name: "getColumnIndex",
                proto: "(Ljava/lang/String;)I",
                handler: get_column_index,
            },
            MethodSpec {
                name: "getColumnIndexOrThrow",
                proto: "(Ljava/lang/String;)I",
                handler: get_column_index,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: close,
            },
            MethodSpec {
                name: "getString",
                proto: "(I)Ljava/lang/String;",
                handler: get_string,
            },
            MethodSpec {
                name: "getInt",
                proto: "(I)I",
                handler: get_int,
            },
            MethodSpec {
                name: "getLong",
                proto: "(I)J",
                handler: get_long,
            },
            MethodSpec {
                name: "isNull",
                proto: "(I)Z",
                handler: is_null,
            },
            MethodSpec {
                name: "getBlob",
                proto: "(I)[B",
                handler: get_blob,
            },
            MethodSpec {
                name: "getCount",
                proto: "()I",
                handler: get_count,
            },
            MethodSpec {
                name: "moveToFirst",
                proto: "()Z",
                handler: move_to_first,
            },
            MethodSpec {
                name: "moveToNext",
                proto: "()Z",
                handler: move_to_next,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/CrossProcessCursor;",
        superclass: None,
        interfaces: &["Landroid/database/Cursor;"],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/AbstractCursor;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/database/CrossProcessCursor;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        // cite: frameworks-base AbstractCursor.java#close
        methods: &[MethodSpec {
            name: "close",
            proto: "()V",
            handler: close,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/AbstractWindowedCursor;",
        superclass: Some("Landroid/database/AbstractCursor;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/DatabaseErrorHandler;",
        superclass: None,
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_INTERFACE | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[],
    },
    // cite: frameworks-base DefaultDatabaseErrorHandler.java#DefaultDatabaseErrorHandler
    FrameworkClassSpec {
        descriptor: "Landroid/database/DefaultDatabaseErrorHandler;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Landroid/database/DatabaseErrorHandler;"],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: Some(FrameworkNewInstanceKind::PublicZeroArgumentConstructor),
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "()V",
            handler: noop_init,
        }],
    },
];

fn noop_init(_call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn get_column_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_column_count(invocation)
        .map(DexExecutionResult::Int))
}

fn get_column_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_column_name(invocation)
        .map(|name| DexExecutionResult::Value(DexValue::String(Rc::from(name)))))
}

fn get_column_index(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_column_index(invocation)
        .map(DexExecutionResult::Int))
}

fn close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_close(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn get_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_string(invocation)
        .map(DexExecutionResult::Value))
}

// cite: frameworks-base Cursor.java#getBlob
fn get_blob(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_blob(invocation)
        .map(DexExecutionResult::Value))
}

fn get_int(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_int(invocation)
        .map(DexExecutionResult::Int))
}

fn get_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_long(invocation)
        .map(|value| DexExecutionResult::Value(DexValue::Long(value))))
}

fn is_null(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_is_null(invocation)
        .map(DexExecutionResult::Int))
}

fn get_count(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_get_count(invocation)
        .map(DexExecutionResult::Int))
}

fn move_to_first(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_move_to_first(invocation)
        .map(DexExecutionResult::Int))
}

fn move_to_next(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_move_to_next(invocation)
        .map(DexExecutionResult::Int))
}
