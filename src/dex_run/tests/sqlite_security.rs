use std::path::Path;

use rusqlite::types::Value;

use super::super::*;
use super::helpers::TestDirectory;

#[test]
fn sqlite_authorizer_blocks_host_filename_operations_and_preserves_plain_vacuum() {
    let directory = TestDirectory::new("filename-operations");
    let program = DexProgram::new(Vec::new());
    let database = DexValue::Reference(std::rc::Rc::from("database"));
    let database_path = directory.join("main.db");
    program
        .fw()
        .register_sqlite_database_path(&database, &database_path)
        .unwrap();

    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "CREATE TABLE records (value INTEGER)",
            &[],
        ),
        Some(())
    );
    assert_eq!(
        program
            .fw()
            .sqlite_execute_database_sql(&database, "INSERT INTO records VALUES (1)", &[],),
        Some(())
    );
    assert_eq!(
        program
            .fw()
            .sqlite_execute_database_sql(&database, "VACUUM", &[]),
        Some(())
    );

    let literal_attachment = directory.join("literal.db");
    let literal_sql = format!(
        "ATTACH DATABASE {} AS literal",
        sqlite_test_path_literal(&literal_attachment)
    );
    assert_eq!(
        program
            .fw()
            .sqlite_execute_database_sql(&database, &literal_sql, &[]),
        None
    );

    let expression_attachment = directory.join("expression.db");
    let expression_stem = directory.join("expression");
    let expression_sql = format!(
        "ATTACH DATABASE ({} || '.db') AS expression",
        sqlite_test_path_literal(&expression_stem)
    );
    assert_eq!(
        program
            .fw()
            .sqlite_execute_database_sql(&database, &expression_sql, &[]),
        None
    );

    let bound_attachment = directory.join("bound.db");
    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "ATTACH DATABASE ? AS bound",
            &[Value::Text(bound_attachment.to_string_lossy().into_owned())],
        ),
        None
    );

    let uri_attachment = directory.join("uri.db");
    let uri = format!(
        "file:{}?mode=rwc&cache=shared",
        uri_attachment.to_string_lossy()
    );
    let uri_sql = format!(
        "ATTACH DATABASE {} AS uri",
        sqlite_test_string_literal(&uri)
    );
    assert_eq!(
        program
            .fw()
            .sqlite_execute_database_sql(&database, &uri_sql, &[]),
        None
    );

    let vacuum_output = directory.join("vacuum.db");
    let vacuum_sql = format!("VACUUM INTO {}", sqlite_test_path_literal(&vacuum_output));
    assert_eq!(
        program
            .fw()
            .sqlite_execute_database_sql(&database, &vacuum_sql, &[]),
        None
    );

    let bound_vacuum_output = directory.join("bound-vacuum.db");
    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "VACUUM INTO ?",
            &[Value::Text(
                bound_vacuum_output.to_string_lossy().into_owned(),
            )],
        ),
        None
    );

    let query_vacuum_output = directory.join("query-vacuum.db");
    let query_vacuum_sql = format!(
        "VACUUM INTO {}",
        sqlite_test_path_literal(&query_vacuum_output)
    );
    assert!(program
        .fw()
        .sqlite_raw_query_result(&database, &query_vacuum_sql, &[])
        .is_none());

    for path in [
        literal_attachment,
        expression_attachment,
        bound_attachment,
        uri_attachment,
        vacuum_output,
        bound_vacuum_output,
        query_vacuum_output,
    ] {
        assert!(!path.exists(), "SQLite created `{}`", path.display());
    }

    let result = program
        .fw()
        .sqlite_raw_query_result(&database, "SELECT COUNT(*) FROM records", &[])
        .unwrap();
    assert_eq!(result.rows, vec![vec![DexValue::Long(1)]]);
}

#[test]
fn sqlite_authorizer_blocks_host_path_pragmas_and_preserves_schema_pragmas() {
    let directory = TestDirectory::new("path-pragmas");
    let program = DexProgram::new(Vec::new());
    let database = DexValue::Reference(std::rc::Rc::from("database"));
    let database_path = directory.join("main.db");
    program
        .fw()
        .register_sqlite_database_path(&database, &database_path)
        .unwrap();
    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "CREATE TABLE records (value INTEGER)",
            &[],
        ),
        Some(())
    );

    assert!(program
        .fw()
        .sqlite_raw_query_result(&database, "PrAgMa DaTaBaSe_LiSt", &[])
        .is_none());
    assert!(program
        .fw()
        .sqlite_raw_query_result(&database, "SELECT file FROM pragma_database_list", &[])
        .is_none());
    assert!(program
        .fw()
        .sqlite_raw_query_result(&database, "PRAGMA temp_store_directory", &[])
        .is_none());

    let directory_pragma = format!(
        "PRAGMA temp_store_directory = {}",
        sqlite_test_path_literal(&directory)
    );
    assert_eq!(
        program
            .fw()
            .sqlite_execute_database_sql(&database, &directory_pragma, &[]),
        None
    );

    let table_info = program
        .fw()
        .sqlite_raw_query_result(&database, "PRAGMA table_info(records)", &[])
        .unwrap();
    assert_eq!(table_info.rows.len(), 1);
    assert_eq!(
        table_info.rows[0][1],
        DexValue::String(std::rc::Rc::from("value"))
    );
}

// cite: frameworks-base SQLiteDatabase.java#execSQL
// cite: frameworks-base SQLiteConnection.java#acquirePreparedStatement
#[test]
fn sqlite_exec_sql_ignores_statements_after_the_first_android_statement() {
    let directory = TestDirectory::new("single-statement");
    let program = DexProgram::new(Vec::new());
    let database = DexValue::Reference(std::rc::Rc::from("database"));
    program
        .fw()
        .register_sqlite_database_path(&database, &directory.join("main.db"))
        .unwrap();
    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "CREATE TABLE records (value INTEGER)",
            &[],
        ),
        Some(())
    );
    assert_eq!(
        program.fw().sqlite_execute_database_sql(
            &database,
            "INSERT INTO records VALUES (1); INSERT INTO records VALUES (2)",
            &[],
        ),
        Some(())
    );

    let result = program
        .fw()
        .sqlite_raw_query_result(&database, "SELECT value FROM records", &[])
        .unwrap();
    assert_eq!(result.rows, vec![vec![DexValue::Long(1)]]);
}

fn sqlite_test_path_literal(path: &Path) -> String {
    sqlite_test_string_literal(&path.to_string_lossy())
}

fn sqlite_test_string_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}
