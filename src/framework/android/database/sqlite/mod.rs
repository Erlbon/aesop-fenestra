pub(crate) mod bridge_impl;
pub(crate) mod impls;

use crate::dex_interpreter::{DexExecutionResult, DexValue};
use crate::error::Result;
use crate::framework::{
    FrameworkCall, FrameworkClassSpec, MethodSpec, ACC_ABSTRACT, ACC_FINAL, ACC_INTERFACE,
    ACC_PUBLIC,
};

const PROGRAM_BIND_METHODS: &[MethodSpec] = &[
    MethodSpec {
        name: "bindString",
        proto: "(ILjava/lang/String;)V",
        handler: program_bind_string,
    },
    MethodSpec {
        name: "bindLong",
        proto: "(IJ)V",
        handler: program_bind_long,
    },
    MethodSpec {
        name: "bindNull",
        proto: "(I)V",
        handler: program_bind_null,
    },
    MethodSpec {
        name: "bindBlob",
        proto: "(I[B)V",
        handler: program_bind_blob,
    },
    MethodSpec {
        name: "clearBindings",
        proto: "()V",
        handler: program_clear_bindings,
    },
];

// cite: frameworks-base SQLiteClosable.java#SQLiteClosable, close
// cite: frameworks-base SQLiteCursor.java#SQLiteCursor
// cite: frameworks-base SQLiteCursorDriver.java#SQLiteCursorDriver
// cite: frameworks-base SQLiteDatabase.java#SQLiteDatabase, CursorFactory, execSQL, beginTransaction, beginTransactionNonExclusive, setTransactionSuccessful, endTransaction, inTransaction, insert, delete, isOpen, getVersion, setVersion, setMaxSqlCacheSize, compileStatement, rawQuery, rawQueryWithFactory
// cite: frameworks-base SQLiteOpenHelper.java#SQLiteOpenHelper, getWritableDatabase, getReadableDatabase, setWriteAheadLoggingEnabled, getDatabaseName, close
// cite: frameworks-base SQLiteProgram.java#SQLiteProgram, bindString, bindLong, bindNull, clearBindings
// cite: frameworks-base SQLiteQuery.java#SQLiteQuery
// cite: frameworks-base SQLiteStatement.java#SQLiteStatement, execute, executeInsert
pub(crate) const CLASSES: &[FrameworkClassSpec] = &[
    FrameworkClassSpec {
        descriptor: "Landroid/database/sqlite/SQLiteClosable;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/io/Closeable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "close",
            proto: "()V",
            handler: closable_close,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/sqlite/SQLiteCursorDriver;",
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
        descriptor: "Landroid/database/sqlite/SQLiteCursor;",
        superclass: Some("Landroid/database/AbstractWindowedCursor;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[MethodSpec {
            name: "<init>",
            proto: "(Landroid/database/sqlite/SQLiteCursorDriver;Ljava/lang/String;Landroid/database/sqlite/SQLiteQuery;)V",
            handler: cursor_init,
        }],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/sqlite/SQLiteDatabase$CursorFactory;",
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
        descriptor: "Landroid/database/sqlite/SQLiteDatabase;",
        superclass: Some("Landroid/database/sqlite/SQLiteClosable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "execSQL",
                proto: "(Ljava/lang/String;)V",
                handler: db_exec_sql,
            },
            MethodSpec {
                name: "execSQL",
                proto: "(Ljava/lang/String;[Ljava/lang/Object;)V",
                handler: db_exec_sql,
            },
            MethodSpec {
                name: "beginTransaction",
                proto: "()V",
                handler: db_begin_transaction,
            },
            MethodSpec {
                name: "beginTransactionNonExclusive",
                proto: "()V",
                handler: db_begin_transaction_non_exclusive,
            },
            MethodSpec {
                name: "setTransactionSuccessful",
                proto: "()V",
                handler: db_set_transaction_successful,
            },
            MethodSpec {
                name: "endTransaction",
                proto: "()V",
                handler: db_end_transaction,
            },
            MethodSpec {
                name: "inTransaction",
                proto: "()Z",
                handler: db_in_transaction,
            },
            MethodSpec {
                name: "insert",
                proto: "(Ljava/lang/String;Ljava/lang/String;Landroid/content/ContentValues;)J",
                handler: db_insert,
            },
            MethodSpec {
                name: "delete",
                proto: "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;)I",
                handler: db_delete,
            },
            MethodSpec {
                name: "isOpen",
                proto: "()Z",
                handler: db_is_open,
            },
            MethodSpec {
                name: "isWriteAheadLoggingEnabled",
                proto: "()Z",
                handler: db_is_wal_enabled,
            },
            MethodSpec {
                name: "getVersion",
                proto: "()I",
                handler: db_get_version,
            },
            MethodSpec {
                name: "setVersion",
                proto: "(I)V",
                handler: db_set_version,
            },
            MethodSpec {
                name: "setMaxSqlCacheSize",
                proto: "(I)V",
                handler: db_set_max_sql_cache_size,
            },
            // cite: frameworks-base SQLiteDatabase.java#setForeignKeyConstraintsEnabled
            MethodSpec {
                name: "setForeignKeyConstraintsEnabled",
                proto: "(Z)V",
                handler: db_set_foreign_key_constraints_enabled,
            },
            MethodSpec {
                name: "compileStatement",
                proto: "(Ljava/lang/String;)Landroid/database/sqlite/SQLiteStatement;",
                handler: db_compile_statement,
            },
            MethodSpec {
                name: "rawQuery",
                proto: "(Ljava/lang/String;[Ljava/lang/String;)Landroid/database/Cursor;",
                handler: db_raw_query,
            },
            MethodSpec {
                name: "rawQueryWithFactory",
                proto: "(Landroid/database/sqlite/SQLiteDatabase$CursorFactory;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;",
                handler: db_raw_query_with_factory,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/sqlite/SQLiteOpenHelper;",
        superclass: Some("Ljava/lang/Object;"),
        interfaces: &["Ljava/lang/AutoCloseable;"],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/String;Landroid/database/sqlite/SQLiteDatabase$CursorFactory;I)V",
                handler: helper_init_4,
            },
            MethodSpec {
                name: "<init>",
                proto: "(Landroid/content/Context;Ljava/lang/String;Landroid/database/sqlite/SQLiteDatabase$CursorFactory;ILandroid/database/DatabaseErrorHandler;)V",
                handler: helper_init_5,
            },
            MethodSpec {
                name: "getWritableDatabase",
                proto: "()Landroid/database/sqlite/SQLiteDatabase;",
                handler: helper_get_writable_database,
            },
            MethodSpec {
                name: "getReadableDatabase",
                proto: "()Landroid/database/sqlite/SQLiteDatabase;",
                handler: helper_get_writable_database,
            },
            MethodSpec {
                name: "setWriteAheadLoggingEnabled",
                proto: "(Z)V",
                handler: helper_set_wal,
            },
            MethodSpec {
                name: "getDatabaseName",
                proto: "()Ljava/lang/String;",
                handler: helper_get_database_name,
            },
            MethodSpec {
                name: "close",
                proto: "()V",
                handler: helper_close,
            },
        ],
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/sqlite/SQLiteProgram;",
        superclass: Some("Landroid/database/sqlite/SQLiteClosable;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_ABSTRACT,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: PROGRAM_BIND_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/sqlite/SQLiteQuery;",
        superclass: Some("Landroid/database/sqlite/SQLiteProgram;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: PROGRAM_BIND_METHODS,
    },
    FrameworkClassSpec {
        descriptor: "Landroid/database/sqlite/SQLiteStatement;",
        superclass: Some("Landroid/database/sqlite/SQLiteProgram;"),
        interfaces: &[],
        modifiers: ACC_PUBLIC | ACC_FINAL,
        new_instance: None,
        enum_constants: &[],
        static_fields: &[],
        instance_fields: &[],
        methods: &[
            MethodSpec {
                name: "bindString",
                proto: "(ILjava/lang/String;)V",
                handler: program_bind_string,
            },
            MethodSpec {
                name: "bindLong",
                proto: "(IJ)V",
                handler: program_bind_long,
            },
            MethodSpec {
                name: "bindNull",
                proto: "(I)V",
                handler: program_bind_null,
            },
            MethodSpec {
                name: "bindBlob",
                proto: "(I[B)V",
                handler: program_bind_blob,
            },
            MethodSpec {
                name: "clearBindings",
                proto: "()V",
                handler: program_clear_bindings,
            },
            MethodSpec {
                name: "execute",
                proto: "()V",
                handler: statement_execute,
            },
            MethodSpec {
                name: "executeInsert",
                proto: "()J",
                handler: statement_execute_insert,
            },
            // cite: frameworks-base SQLiteStatement.java#executeUpdateDelete
            MethodSpec {
                name: "executeUpdateDelete",
                proto: "()I",
                handler: statement_execute_update_delete,
            },
        ],
    },
];

fn helper_init_4(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_initialize_sqlite_open_helper(invocation, false)
        .map(|()| DexExecutionResult::Void))
}

fn helper_init_5(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_initialize_sqlite_open_helper(invocation, true)
        .map(|()| DexExecutionResult::Void))
}

fn helper_get_writable_database(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_writable_database(invocation)
        .map(DexExecutionResult::Value))
}

fn helper_set_wal(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_open_helper_set_wal(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn helper_get_database_name(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_open_helper_database_name(invocation)
        .map(DexExecutionResult::Value))
}

fn helper_close(_: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    Ok(Some(DexExecutionResult::Void))
}

fn db_exec_sql(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_database_exec_sql(invocation))
}

fn db_begin_transaction(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_begin_transaction(invocation, true))
}

fn db_begin_transaction_non_exclusive(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_begin_transaction(invocation, false))
}

fn db_set_transaction_successful(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_set_transaction_successful(invocation))
}

fn db_end_transaction(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_end_transaction(invocation))
}

fn db_in_transaction(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_in_transaction(invocation)
        .map(DexExecutionResult::Int))
}

fn db_insert(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_insert_content_values(invocation)
        .map(|row_id| DexExecutionResult::Value(DexValue::Long(row_id))))
}

fn db_delete(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_delete(invocation)
        .map(DexExecutionResult::Int))
}

fn db_is_open(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_is_open(invocation)
        .map(|()| DexExecutionResult::Int(1)))
}

// cite: frameworks-base SQLiteDatabase.java#isWriteAheadLoggingEnabled
fn db_is_wal_enabled(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_wal_enabled(invocation)
        .map(|enabled| DexExecutionResult::Int(i32::from(enabled))))
}

// cite: frameworks-base SQLiteProgram.java#bindBlob
fn program_bind_blob(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    if matches!(invocation.arguments.get(2), Some(DexValue::Null)) {
        return Ok(Some(DexExecutionResult::Throw(
            call.alloc_object("Ljava/lang/IllegalArgumentException;"),
        )));
    }
    Ok(call
        .vm()
        .fw_sqlite_program_bind_blob(invocation)
        .map(|()| DexExecutionResult::Void))
}
fn db_get_version(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_version(invocation)
        .map(DexExecutionResult::Int))
}

fn db_set_version(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_set_version(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn db_set_max_sql_cache_size(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_int_configuration(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn db_set_foreign_key_constraints_enabled(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some([database, DexValue::Int(enabled)]) = call.args() else {
        return Ok(None);
    };
    let sql = if *enabled != 0 {
        "PRAGMA foreign_keys=ON"
    } else {
        "PRAGMA foreign_keys=OFF"
    };
    let database = database.clone();
    Ok(call
        .vm()
        .sqlite_execute_database_sql(&database, sql, &[])
        .map(|()| DexExecutionResult::Void))
}

fn db_compile_statement(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_compile_statement(invocation)
        .map(DexExecutionResult::Value))
}

fn db_raw_query(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_database_raw_query(invocation))
}

fn db_raw_query_with_factory(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_database_raw_query_with_factory(invocation))
}

fn program_bind_string(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_program_bind_string(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn program_bind_long(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_program_bind_long(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn program_bind_null(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_program_bind_null(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn program_clear_bindings(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_statement_clear_bindings(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn statement_execute(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_statement_execute(invocation))
}

fn statement_execute_insert(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call.vm().fw_sqlite_statement_execute_insert(invocation))
}

// cite: frameworks-base SQLiteStatement.java#executeUpdateDelete
fn statement_execute_update_delete(
    call: &mut FrameworkCall<'_>,
) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_statement_execute_update_delete(invocation))
}

fn cursor_init(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_cursor_constructor(invocation)
        .map(|()| DexExecutionResult::Void))
}

fn closable_close(call: &mut FrameworkCall<'_>) -> Result<Option<DexExecutionResult>> {
    let Some(invocation) = call.invocation() else {
        return Ok(None);
    };
    Ok(call
        .vm()
        .fw_sqlite_closable_close(invocation)
        .map(|()| DexExecutionResult::Void))
}
