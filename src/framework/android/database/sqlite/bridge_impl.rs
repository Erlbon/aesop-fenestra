use crate::framework::prelude::*;

impl dyn FrameworkVm + '_ {
    fn initialize_content_observer(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        match &invocation.arguments[1] {
            DexValue::Null => {}
            value if dex_value_is_object_like(value) => {}
            _ => return None,
        }

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &content_observer_handler_field(),
            invocation.arguments[1].clone(),
        )
        .then_some(())
    }

    fn initialize_sqlite_open_helper(
        &self,
        invocation: &DexInvocation,
        has_error_handler: bool,
    ) -> Option<()> {
        let expected_len = if has_error_handler { 6 } else { 5 };
        if invocation.arguments.len() != expected_len
            || !dex_value_is_object_like(&invocation.arguments[0])
        {
            return None;
        }

        if !dex_value_is_nullable_object_like(&invocation.arguments[1]) {
            return None;
        }
        match &invocation.arguments[2] {
            DexValue::String(_) | DexValue::Null => {}
            _ => return None,
        }
        if !dex_value_is_nullable_object_like(&invocation.arguments[3]) {
            return None;
        }
        let DexValue::Int(_) = invocation.arguments[4] else {
            return None;
        };
        if has_error_handler && !dex_value_is_nullable_object_like(&invocation.arguments[5]) {
            return None;
        }

        let receiver = &invocation.arguments[0];
        self.write_stored_instance_field(
            receiver,
            &sqlite_open_helper_context_field(),
            sqlite_nullable_object_value(&invocation.arguments[1]),
        );
        self.write_stored_instance_field(
            receiver,
            &sqlite_open_helper_name_field(),
            invocation.arguments[2].clone(),
        );
        self.write_stored_instance_field(
            receiver,
            &sqlite_open_helper_factory_field(),
            sqlite_nullable_object_value(&invocation.arguments[3]),
        );
        self.write_stored_instance_field(
            receiver,
            &sqlite_open_helper_version_field(),
            invocation.arguments[4].clone(),
        );
        if has_error_handler {
            self.write_stored_instance_field(
                receiver,
                &sqlite_open_helper_error_handler_field(),
                sqlite_nullable_object_value(&invocation.arguments[5]),
            );
        }

        Some(())
    }

    fn sqlite_writable_database(&self, invocation: &DexInvocation) -> Result<DexValue> {
        let helper = invocation.arguments.first().ok_or_else(|| {
            FenestraError::new("SQLiteOpenHelper.getWritableDatabase missing receiver")
        })?;
        let database = sqlite_writable_database_reference(helper);
        let database_name =
            match self.read_stored_instance_field(helper, &sqlite_open_helper_name_field()) {
                Some(DexValue::String(name)) => Some(name),
                Some(DexValue::Null) | Some(DexValue::Int(0)) | None => None,
                Some(value) => {
                    return Err(FenestraError::new(format!(
                        "SQLiteOpenHelper database name is not a string\nvalue: {value}"
                    )))
                }
            };
        let context = self
            .read_stored_instance_field(helper, &sqlite_open_helper_context_field())
            .ok_or_else(|| {
                FenestraError::new("SQLiteOpenHelper has no Context storage identity")
            })?;
        self.register_sqlite_database_name(&database, &context, database_name.as_deref())?;

        self.dispatch_sqlite_open_helper_lifecycle(helper, &database)?;
        Ok(database)
    }

    fn dispatch_sqlite_open_helper_lifecycle(
        &self,
        helper: &DexValue,
        database: &DexValue,
    ) -> Result<()> {
        if self
            .framework()
            .storage
            .borrow()
            .sqlite_open_helpers_opened
            .contains(&map_identity_key(helper))
        {
            return Ok(());
        }

        let requested_version = match self
            .read_stored_instance_field(helper, &sqlite_open_helper_version_field())
            .unwrap_or(DexValue::Int(0))
        {
            DexValue::Int(version) => version,
            value => {
                return Err(FenestraError::new(format!(
                    "SQLiteOpenHelper version is not an int\nvalue: {value}"
                )))
            }
        };
        let current_version = self
            .sqlite_database_user_version(database)
            .ok_or_else(|| FenestraError::new("failed to read SQLite user_version"))?;

        self.execute_optional_sqlite_open_helper_method(helper, database, "onConfigure")?;
        if current_version == 0 {
            self.execute_optional_sqlite_open_helper_method(helper, database, "onCreate")?;
        } else if current_version < requested_version {
            self.execute_optional_sqlite_open_helper_version_method(
                helper,
                database,
                "onUpgrade",
                current_version,
                requested_version,
            )?;
        } else if current_version > requested_version && requested_version > 0 {
            self.execute_optional_sqlite_open_helper_version_method(
                helper,
                database,
                "onDowngrade",
                current_version,
                requested_version,
            )?;
        }
        if requested_version > 0 {
            self.sqlite_set_database_user_version(database, requested_version)
                .ok_or_else(|| FenestraError::new("failed to update SQLite user_version"))?;
        }
        self.execute_optional_sqlite_open_helper_method(helper, database, "onOpen")?;
        self.framework()
            .storage
            .borrow_mut()
            .sqlite_open_helpers_opened
            .insert(map_identity_key(helper));

        Ok(())
    }

    fn execute_optional_sqlite_open_helper_method(
        &self,
        helper: &DexValue,
        database: &DexValue,
        method_name: &str,
    ) -> Result<bool> {
        let Some(class_descriptor) = value_class_descriptor(helper) else {
            return Ok(false);
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VL".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec!["Landroid/database/sqlite/SQLiteDatabase;".to_owned()],
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(false);
        };
        let result = self.execute_method(
            None,
            &resolved,
            Some(&[helper.clone(), database.clone()]),
            0,
        )?;

        match result {
            DexExecutionResult::Void => Ok(true),
            DexExecutionResult::Throw(value) => Err(FenestraError::new(format!(
                "SQLiteOpenHelper lifecycle method threw\nclass: {class_descriptor}\nmethod: {}\nthrowable: {}{}",
                method.display_signature(),
                value,
                self.sqlite_throwable_summary(&value)
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "SQLiteOpenHelper lifecycle method parked without a guest-thread scheduler\nclass: {class_descriptor}\nmethod: {}",
                    method.display_signature()
                )))
            }
            result => Err(FenestraError::new(format!(
                "SQLiteOpenHelper lifecycle method returned a value\nclass: {class_descriptor}\nmethod: {}\nresult: {result}",
                method.display_signature()
            ))),
        }
    }

    fn execute_optional_sqlite_open_helper_version_method(
        &self,
        helper: &DexValue,
        database: &DexValue,
        method_name: &str,
        old_version: i32,
        new_version: i32,
    ) -> Result<bool> {
        let Some(class_descriptor) = value_class_descriptor(helper) else {
            return Ok(false);
        };
        let method = DexMethodId {
            class_descriptor: class_descriptor.to_owned(),
            name: method_name.to_owned(),
            proto: crate::dex::DexProto {
                shorty: "VLII".to_owned(),
                return_type: "V".to_owned(),
                parameters: vec![
                    "Landroid/database/sqlite/SQLiteDatabase;".to_owned(),
                    "I".to_owned(),
                    "I".to_owned(),
                ],
            },
        };
        let Some(resolved) =
            self.resolve_exact_method_in_class_hierarchy(class_descriptor, &method)?
        else {
            return Ok(false);
        };
        let result = self.execute_method(
            None,
            &resolved,
            Some(&[
                helper.clone(),
                database.clone(),
                DexValue::Int(old_version),
                DexValue::Int(new_version),
            ]),
            0,
        )?;

        match result {
            DexExecutionResult::Void => Ok(true),
            DexExecutionResult::Throw(value) => Err(FenestraError::new(format!(
                "SQLiteOpenHelper lifecycle method threw\nclass: {class_descriptor}\nmethod: {}\nthrowable: {}{}",
                method.display_signature(),
                value,
                self.sqlite_throwable_summary(&value)
            ))),
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                Err(FenestraError::new(format!(
                    "SQLiteOpenHelper lifecycle method parked without a guest-thread scheduler\nclass: {class_descriptor}\nmethod: {}",
                    method.display_signature()
                )))
            }
            result => Err(FenestraError::new(format!(
                "SQLiteOpenHelper lifecycle method returned a value\nclass: {class_descriptor}\nmethod: {}\nresult: {result}",
                method.display_signature()
            ))),
        }
    }

    fn sqlite_throwable_summary(&self, throwable: &DexValue) -> String {
        let Some(DexValue::String(message)) =
            self.read_stored_instance_field(throwable, &sqlite_throwable_detail_message_field())
        else {
            return String::new();
        };

        format!("\nmessage: {message}")
    }

    fn sqlite_open_helper_set_write_ahead_logging_enabled(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let DexValue::Int(enabled) = invocation.arguments[1] else {
            return None;
        };
        let enabled = if enabled == 0 { 0 } else { 1 };

        self.write_stored_instance_field(
            &invocation.arguments[0],
            &sqlite_open_helper_write_ahead_logging_field(),
            DexValue::Int(enabled),
        )
        .then_some(())
    }

    fn sqlite_open_helper_database_name(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.read_stored_instance_field(&invocation.arguments[0], &sqlite_open_helper_name_field())
    }

    fn sqlite_database_exec_sql(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<(), SqliteTransactionError>> {
        if invocation.arguments.len() < 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let sql_text: std::rc::Rc<str> =
            std::rc::Rc::from(self.string_text(&invocation.arguments[1])?);
        let sql = &sql_text;
        let bind_args = match invocation.arguments.get(2) {
            Some(value) => self.sqlite_value_args_from_array(value)?,
            None => Vec::new(),
        };

        if std::env::var_os("AESOP_FENESTRA_SQLITE_TRACE").is_some() {
            eprintln!(
                "SQLite execSQL: database={} sql=`{}` binds={}",
                map_identity_key(&invocation.arguments[0]),
                sql,
                bind_args.len()
            );
        }

        if let Some(result) = self.sqlite_execute_special(&invocation.arguments[0], sql) {
            return Some(result);
        }
        self.sqlite_execute_database_sql(&invocation.arguments[0], sql, &bind_args)?;
        Some(Ok(()))
    }

    fn sqlite_database_version(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        self.sqlite_database_user_version(&invocation.arguments[0])
    }

    fn sqlite_database_set_version(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(version) = invocation.arguments[1] else {
            return None;
        };

        self.sqlite_set_database_user_version(&invocation.arguments[0], version)?;
        Some(())
    }

    fn sqlite_database_compile_statement(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let sql_text: std::rc::Rc<str> =
            std::rc::Rc::from(self.string_text(&invocation.arguments[1])?);
        let sql = &sql_text;

        let statement = DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/database/sqlite/SQLiteStatement;:{}:{}",
            map_identity_key(&invocation.arguments[0]),
            stable_hash_i32(sql)
        )));
        let key = map_identity_key(&statement);
        {
            let mut runtime = self.framework().storage.borrow_mut();
            runtime
                .sqlite_statement_database
                .insert(key.clone(), invocation.arguments[0].clone());
            runtime.sqlite_statement_sql.insert(key, sql.to_string());
        }

        Some(statement)
    }

    fn sqlite_statement_bind_value(
        &self,
        invocation: &DexInvocation,
        value: fn(&DexInvocation) -> Option<(i32, DexValue)>,
    ) -> Option<()> {
        if !dex_value_is_object_like(invocation.arguments.first()?) {
            return None;
        }
        let (index, value) = value(invocation)?;
        self.write_sqlite_bind(&invocation.arguments[0], index, value)
            .then_some(())
    }

    // cite: frameworks-base SQLiteProgram.java#bindString, bindLong
    fn write_sqlite_bind(&self, statement: &DexValue, index: i32, value: DexValue) -> bool {
        let Ok(index) = usize::try_from(index) else {
            return false;
        };
        let key = map_identity_key(statement);
        self.framework()
            .storage
            .borrow_mut()
            .sqlite_bind_values
            .insert((key, index), value);
        true
    }

    fn sqlite_statement_clear_bindings(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let statement_key = map_identity_key(&invocation.arguments[0]);
        self.framework()
            .storage
            .borrow_mut()
            .sqlite_bind_values
            .retain(|(owner_key, _), _| owner_key != &statement_key);

        Some(())
    }

    fn sqlite_statement_execute(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<(), SqliteTransactionError>> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let statement = &invocation.arguments[0];
        let sql = self.sqlite_statement_sql(statement)?;

        if std::env::var_os("AESOP_FENESTRA_SQLITE_TRACE").is_some() {
            eprintln!("SQLite statement execute: sql=`{sql}`");
        }

        let database = self
            .framework()
            .storage
            .borrow()
            .sqlite_statement_database
            .get(&map_identity_key(statement))
            .cloned()?;
        if let Some(result) = self.sqlite_execute_special(&database, &sql) {
            return Some(result);
        }
        self.sqlite_execute_statement(statement)?;
        Some(Ok(()))
    }

    fn sqlite_statement_execute_insert(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<i64, SqliteTransactionError>> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }

        let statement = &invocation.arguments[0];
        let database = self
            .framework()
            .storage
            .borrow()
            .sqlite_statement_database
            .get(&map_identity_key(statement))
            .cloned()?;
        let sql = self.sqlite_statement_sql(statement)?;
        if let Some(result) = self.sqlite_execute_special(&database, &sql) {
            return Some(result.map(|()| 0));
        }
        Some(Ok(self.sqlite_execute_insert_statement(statement)?))
    }

    // cite: frameworks-base SQLiteStatement.java#executeUpdateDelete
    fn sqlite_statement_execute_update_delete(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<i32, SqliteTransactionError>> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let statement = &invocation.arguments[0];
        let database = self
            .framework()
            .storage
            .borrow()
            .sqlite_statement_database
            .get(&map_identity_key(statement))
            .cloned()?;
        let sql = self.sqlite_statement_sql(statement)?;
        if let Some(result) = self.sqlite_execute_special(&database, &sql) {
            return Some(result.map(|()| 0));
        }
        self.sqlite_execute_update_delete_statement(statement)
    }

    // cite: frameworks-base SQLiteDatabase.java#rawQuery
    fn sqlite_database_raw_query(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<DexValue, SqliteTransactionError>> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let bridged = DexInvocation {
            kind: invocation.kind,
            range: invocation.range,
            method_index: invocation.method_index,
            argument_registers: Default::default(),
            arguments: smallvec::smallvec![
                invocation.arguments[0].clone(),
                DexValue::Null,
                invocation.arguments[1].clone(),
                invocation.arguments[2].clone(),
                DexValue::Null,
            ],
        };
        self.sqlite_database_raw_query_with_factory(&bridged)
    }

    fn sqlite_database_raw_query_with_factory(
        &self,
        invocation: &DexInvocation,
    ) -> Option<std::result::Result<DexValue, SqliteTransactionError>> {
        if invocation.arguments.len() != 5 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        if !dex_value_is_nullable_object_like(&invocation.arguments[1]) {
            return None;
        }
        let query_text: std::rc::Rc<str> =
            std::rc::Rc::from(self.string_text(&invocation.arguments[2])?);
        let query = &query_text;
        if !dex_value_is_nullable_object_like(&invocation.arguments[3]) {
            return None;
        }
        match &invocation.arguments[4] {
            DexValue::String(_) | DexValue::Null | DexValue::Int(0) => {}
            _ => return None,
        }

        let query_program = DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/database/sqlite/SQLiteQuery;:sqlite:{}:{}",
            map_identity_key(&invocation.arguments[0]),
            stable_hash_i32(query)
        )));
        self.sqlite_bind_selection_args_to_query(&query_program, &invocation.arguments[3])?;

        let cursor = if dex_value_is_object_like(&invocation.arguments[1]) {
            self.sqlite_cursor_from_factory(
                &invocation.arguments[1],
                &invocation.arguments[0],
                query,
                &invocation.arguments[4],
                &query_program,
            )?
        } else {
            DexValue::Reference(std::rc::Rc::from(format!(
                "Landroid/database/Cursor;:sqlite:{}:{}",
                map_identity_key(&invocation.arguments[0]),
                stable_hash_i32(query)
            )))
        };
        let cursor_key = map_identity_key(&cursor);
        let (cursor_state, bind_count) =
            if let Some(result) = self.sqlite_execute_special(&invocation.arguments[0], query) {
                match result {
                    Ok(()) => (
                        SqliteCursorState {
                            columns: Vec::new(),
                            rows: Vec::new(),
                            position: -1,
                        },
                        0,
                    ),
                    Err(error) => return Some(Err(error)),
                }
            } else {
                let bind_args =
                    self.sqlite_bound_query_args(&invocation.arguments[0], query, &query_program)?;
                (
                    self.sqlite_raw_query_result(&invocation.arguments[0], query, &bind_args)?,
                    bind_args.len(),
                )
            };
        if std::env::var_os("AESOP_FENESTRA_SQLITE_TRACE").is_some() {
            eprintln!(
                "SQLite rawQuery: database={} query=`{}` binds={} columns={} rows={}",
                map_identity_key(&invocation.arguments[0]),
                query,
                bind_count,
                cursor_state.columns.len(),
                cursor_state.rows.len()
            );
        }

        self.framework()
            .storage
            .borrow_mut()
            .sqlite_cursors
            .insert(cursor_key, cursor_state);

        Some(Ok(cursor))
    }

    fn sqlite_bind_selection_args_to_query(
        &self,
        query_program: &DexValue,
        selection_args: &DexValue,
    ) -> Option<()> {
        let values = match selection_args {
            DexValue::Null | DexValue::Int(0) => Vec::new(),
            DexValue::Object(_) | DexValue::Reference(_) => self.array_to_vec(selection_args)?,
            DexValue::Uninitialized
            | DexValue::Int(_)
            | DexValue::Long(_)
            | DexValue::Float(_)
            | DexValue::String(_) => return None,
        };

        for (index, value) in values.into_iter().enumerate() {
            let bind_index = i32::try_from(index).ok()?.checked_add(1)?;
            self.write_sqlite_bind(query_program, bind_index, value);
        }

        Some(())
    }

    fn sqlite_cursor_from_factory(
        &self,
        cursor_factory: &DexValue,
        database: &DexValue,
        query: &str,
        edit_table: &DexValue,
        query_program: &DexValue,
    ) -> Option<DexValue> {
        let class_descriptor = value_class_descriptor(cursor_factory)?.to_owned();
        let method = DexMethodId {
            class_descriptor: class_descriptor.clone(),
            name: "newCursor".to_owned(),
            proto: crate::dex::DexProto {
                shorty: "LLLLL".to_owned(),
                return_type: "Landroid/database/Cursor;".to_owned(),
                parameters: vec![
                    "Landroid/database/sqlite/SQLiteDatabase;".to_owned(),
                    "Landroid/database/sqlite/SQLiteCursorDriver;".to_owned(),
                    "Ljava/lang/String;".to_owned(),
                    "Landroid/database/sqlite/SQLiteQuery;".to_owned(),
                ],
            },
        };
        let resolved =
            match self.resolve_exact_method_in_class_hierarchy(&class_descriptor, &method) {
                Ok(Some(resolved)) => resolved,
                Ok(None) => return None,
                Err(error) => {
                    eprintln!("SQLite CursorFactory lookup failed\n  error: {error}");
                    return None;
                }
            };
        let driver = DexValue::Reference(std::rc::Rc::from(format!(
            "Landroid/database/sqlite/SQLiteCursorDriver;:sqlite:{}:{}",
            map_identity_key(database),
            stable_hash_i32(query)
        )));
        let result = match self.execute_method(
            None,
            &resolved,
            Some(&[
                cursor_factory.clone(),
                database.clone(),
                driver,
                edit_table.clone(),
                query_program.clone(),
            ]),
            0,
        ) {
            Ok(result) => result,
            Err(error) => {
                eprintln!("SQLite CursorFactory execution failed\n  error: {error}");
                return None;
            }
        };

        match result {
            DexExecutionResult::Value(value) if dex_value_is_object_like(&value) => Some(value),
            DexExecutionResult::Throw(value) => {
                eprintln!("SQLite CursorFactory threw\n  throwable: {value}");
                None
            }
            DexExecutionResult::Void
            | DexExecutionResult::Int(_)
            | DexExecutionResult::Value(_) => None,
            DexExecutionResult::Parked(execution) => {
                self.discard_parked_execution(&execution);
                None
            }
        }
    }

    fn sqlite_cursor_column_count(&self, invocation: &DexInvocation) -> Option<i32> {
        let cursor_key = sqlite_cursor_key(invocation)?;
        let columns = self.sqlite_cursor_columns(&cursor_key);

        i32::try_from(columns.len()).ok()
    }

    fn sqlite_cursor_column_name(&self, invocation: &DexInvocation) -> Option<String> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        let index = usize::try_from(index).ok()?;
        let cursor_key = map_identity_key(&invocation.arguments[0]);
        let columns = self.sqlite_cursor_columns(&cursor_key);

        columns.get(index).cloned()
    }

    fn sqlite_cursor_column_index(&self, invocation: &DexInvocation) -> Option<i32> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let column_name_text: std::rc::Rc<str> =
            std::rc::Rc::from(self.string_text(&invocation.arguments[1])?);
        let column_name = &column_name_text;
        let cursor_key = map_identity_key(&invocation.arguments[0]);
        let columns = self.sqlite_cursor_columns(&cursor_key);

        Some(sqlite_column_index(&columns, column_name))
    }

    fn sqlite_cursor_columns(&self, cursor_key: &str) -> Vec<String> {
        self.framework()
            .storage
            .borrow()
            .sqlite_cursors
            .get(cursor_key)
            .map(|cursor| cursor.columns.clone())
            .unwrap_or_default()
    }

    // cite: frameworks-base AbstractCursor.java#moveToFirst, moveToPosition
    fn sqlite_cursor_move_to_first(&self, invocation: &DexInvocation) -> Option<i32> {
        let cursor_key = sqlite_cursor_key(invocation)?;
        let mut runtime = self.framework().storage.borrow_mut();
        let cursor = runtime.sqlite_cursors.get_mut(&cursor_key)?;
        if cursor.rows.is_empty() {
            cursor.position = 0;
            return Some(0);
        }
        cursor.position = 0;
        Some(1)
    }

    // cite: frameworks-base Cursor.java#getCount
    fn sqlite_cursor_get_count(&self, invocation: &DexInvocation) -> Option<i32> {
        let cursor_key = sqlite_cursor_key(invocation)?;
        let runtime = self.framework().storage.borrow();
        let cursor = runtime.sqlite_cursors.get(&cursor_key)?;
        i32::try_from(cursor.rows.len()).ok()
    }

    fn sqlite_cursor_move_to_next(&self, invocation: &DexInvocation) -> Option<i32> {
        let cursor_key = sqlite_cursor_key(invocation)?;
        let mut runtime = self.framework().storage.borrow_mut();
        let cursor = runtime.sqlite_cursors.get_mut(&cursor_key)?;
        let next_position = cursor.position.saturating_add(1);
        let row_count = isize::try_from(cursor.rows.len()).ok()?;

        if next_position < row_count {
            cursor.position = next_position;
            return Some(1);
        }

        cursor.position = row_count;
        Some(0)
    }

    fn sqlite_cursor_string(&self, invocation: &DexInvocation) -> Option<DexValue> {
        let value = self.sqlite_cursor_value(invocation)?;

        match value {
            DexValue::String(value) => Some(DexValue::String(value)),
            DexValue::Int(value) => Some(DexValue::String(std::rc::Rc::from(value.to_string()))),
            DexValue::Long(value) => Some(DexValue::String(std::rc::Rc::from(value.to_string()))),
            DexValue::Float(value) => Some(DexValue::String(std::rc::Rc::from(value.to_string()))),
            DexValue::Null => Some(DexValue::Null),
            DexValue::Reference(_) | DexValue::Object(_) | DexValue::Uninitialized => None,
        }
    }

    fn sqlite_cursor_int(&self, invocation: &DexInvocation) -> Option<i32> {
        let value = self.sqlite_cursor_value(invocation)?;

        match value {
            DexValue::Int(value) => Some(value),
            DexValue::Long(value) => i32::try_from(value).ok(),
            DexValue::Float(value) => Some(value as i32),
            DexValue::String(value) => value.parse::<i32>().ok(),
            DexValue::Null => Some(0),
            DexValue::Reference(_) | DexValue::Object(_) | DexValue::Uninitialized => None,
        }
    }

    fn sqlite_cursor_long(&self, invocation: &DexInvocation) -> Option<i64> {
        let value = self.sqlite_cursor_value(invocation)?;

        match value {
            DexValue::Int(value) => Some(i64::from(value)),
            DexValue::Long(value) => Some(value),
            DexValue::Float(value) => Some(value as i64),
            DexValue::String(value) => value.parse::<i64>().ok(),
            DexValue::Null => Some(0),
            DexValue::Reference(_) | DexValue::Object(_) | DexValue::Uninitialized => None,
        }
    }

    fn sqlite_cursor_is_null(&self, invocation: &DexInvocation) -> Option<i32> {
        let value = self.sqlite_cursor_value(invocation)?;

        Some(i32::from(matches!(value, DexValue::Null)))
    }

    fn sqlite_cursor_value(&self, invocation: &DexInvocation) -> Option<DexValue> {
        if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(column_index) = invocation.arguments[1] else {
            return None;
        };
        let column_index = usize::try_from(column_index).ok()?;
        let cursor_key = map_identity_key(&invocation.arguments[0]);
        let runtime = self.framework().storage.borrow();
        let cursor = runtime.sqlite_cursors.get(&cursor_key)?;
        let position = usize::try_from(cursor.position).ok()?;
        let row = cursor.rows.get(position)?;

        Some(row.get(column_index).cloned().unwrap_or(DexValue::Null))
    }
}

fn content_observer_handler_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/ContentObserver;".to_owned(),
        type_descriptor: "Landroid/os/Handler;".to_owned(),
        name: "mHandler".to_owned(),
    }
}

fn sqlite_open_helper_context_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/sqlite/SQLiteOpenHelper;".to_owned(),
        type_descriptor: "Landroid/content/Context;".to_owned(),
        name: "mContext".to_owned(),
    }
}

fn sqlite_open_helper_name_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/sqlite/SQLiteOpenHelper;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "mName".to_owned(),
    }
}

fn sqlite_open_helper_factory_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/sqlite/SQLiteOpenHelper;".to_owned(),
        type_descriptor: "Landroid/database/sqlite/SQLiteDatabase$CursorFactory;".to_owned(),
        name: "mFactory".to_owned(),
    }
}

fn sqlite_open_helper_version_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/sqlite/SQLiteOpenHelper;".to_owned(),
        type_descriptor: "I".to_owned(),
        name: "mNewVersion".to_owned(),
    }
}

fn sqlite_open_helper_error_handler_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/sqlite/SQLiteOpenHelper;".to_owned(),
        type_descriptor: "Landroid/database/DatabaseErrorHandler;".to_owned(),
        name: "mErrorHandler".to_owned(),
    }
}

fn sqlite_open_helper_write_ahead_logging_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Landroid/database/sqlite/SQLiteOpenHelper;".to_owned(),
        type_descriptor: "Z".to_owned(),
        name: "mEnableWriteAheadLogging".to_owned(),
    }
}

fn sqlite_writable_database_reference(helper: &DexValue) -> DexValue {
    DexValue::Reference(std::rc::Rc::from(format!(
        "Landroid/database/sqlite/SQLiteDatabase;:{}",
        map_identity_key(helper)
    )))
}

fn sqlite_throwable_detail_message_field() -> DexFieldId {
    DexFieldId {
        class_descriptor: "Ljava/lang/Throwable;".to_owned(),
        type_descriptor: "Ljava/lang/String;".to_owned(),
        name: "detailMessage".to_owned(),
    }
}

fn sqlite_database_is_open(invocation: &DexInvocation) -> Option<()> {
    (invocation.arguments.len() == 1 && dex_value_is_object_like(&invocation.arguments[0]))
        .then_some(())
}

fn sqlite_database_int_configuration(invocation: &DexInvocation) -> Option<()> {
    if invocation.arguments.len() != 2 || !dex_value_is_object_like(&invocation.arguments[0]) {
        return None;
    }
    let DexValue::Int(_) = invocation.arguments[1] else {
        return None;
    };

    Some(())
}

fn sqlite_cursor_reference(invocation: &DexInvocation) -> Option<()> {
    (invocation.arguments.len() == 1 && dex_value_is_object_like(&invocation.arguments[0]))
        .then_some(())
}

fn sqlite_cursor_constructor(invocation: &DexInvocation) -> Option<()> {
    if invocation.arguments.len() != 4 || !dex_value_is_object_like(&invocation.arguments[0]) {
        return None;
    }
    if !dex_value_is_object_like(&invocation.arguments[1]) {
        return None;
    }
    match &invocation.arguments[2] {
        DexValue::String(_) | DexValue::Null | DexValue::Int(0) => {}
        _ => return None,
    }
    if !dex_value_is_object_like(&invocation.arguments[3]) {
        return None;
    }

    Some(())
}

fn sqlite_statement_reference(invocation: &DexInvocation) -> Option<()> {
    (invocation.arguments.len() == 1 && dex_value_is_object_like(&invocation.arguments[0]))
        .then_some(())
}

fn sqlite_statement_bind_long(invocation: &DexInvocation) -> Option<(i32, DexValue)> {
    if invocation.arguments.len() != 4 {
        return None;
    }
    let DexValue::Int(index) = invocation.arguments[1] else {
        return None;
    };
    let DexValue::Long(value) = invocation.arguments[2] else {
        return None;
    };
    let DexValue::Long(high_slot_value) = invocation.arguments[3] else {
        return None;
    };
    if value != high_slot_value {
        return None;
    }

    Some((index, DexValue::Long(value)))
}

fn sqlite_statement_bind_null(invocation: &DexInvocation) -> Option<(i32, DexValue)> {
    if invocation.arguments.len() != 2 {
        return None;
    }
    let DexValue::Int(index) = invocation.arguments[1] else {
        return None;
    };

    Some((index, DexValue::Null))
}

fn sqlite_cursor_key(invocation: &DexInvocation) -> Option<String> {
    (invocation.arguments.len() == 1 && dex_value_is_object_like(&invocation.arguments[0]))
        .then(|| map_identity_key(&invocation.arguments[0]))
}

fn sqlite_column_index(columns: &[String], column_name: &str) -> i32 {
    let target = normalize_sqlite_identifier(column_name);
    columns
        .iter()
        .position(|column| normalize_sqlite_identifier(column) == target)
        .map(|index| i32::try_from(index).unwrap_or(-1))
        .unwrap_or(-1)
}

fn normalize_sqlite_identifier(identifier: &str) -> String {
    let trimmed = identifier
        .trim()
        .trim_matches('`')
        .trim_matches('"')
        .trim_matches('[')
        .trim_matches(']');
    let local_name = trimmed.rsplit('.').next().unwrap_or(trimmed);

    local_name.to_ascii_lowercase()
}

fn sqlite_nullable_object_value(value: &DexValue) -> DexValue {
    match value {
        DexValue::Null | DexValue::Int(0) => DexValue::Null,
        _ => value.clone(),
    }
}

impl dyn FrameworkVm + '_ {
    pub(crate) fn fw_initialize_content_observer(&self, invocation: &DexInvocation) -> Option<()> {
        self.initialize_content_observer(invocation)
    }

    pub(crate) fn fw_initialize_sqlite_open_helper(
        &self,
        invocation: &DexInvocation,
        has_error_handler: bool,
    ) -> Option<()> {
        self.initialize_sqlite_open_helper(invocation, has_error_handler)
    }

    pub(crate) fn fw_sqlite_writable_database(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        match self.sqlite_writable_database(invocation) {
            Ok(value) => Some(value),
            Err(error) => {
                eprintln!("SQLiteOpenHelper lifecycle failed\n  error: {error}");
                None
            }
        }
    }

    pub(crate) fn fw_sqlite_open_helper_set_wal(&self, invocation: &DexInvocation) -> Option<()> {
        self.sqlite_open_helper_set_write_ahead_logging_enabled(invocation)
    }

    pub(crate) fn fw_sqlite_open_helper_database_name(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        self.sqlite_open_helper_database_name(invocation)
    }

    pub(crate) fn fw_sqlite_database_exec_sql(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(match self.sqlite_database_exec_sql(invocation)? {
            Ok(()) => DexExecutionResult::Void,
            Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
        })
    }

    pub(crate) fn fw_sqlite_begin_transaction(
        &self,
        invocation: &DexInvocation,
        exclusive: bool,
    ) -> Option<DexExecutionResult> {
        Some(
            match self.sqlite_begin_transaction(invocation, exclusive)? {
                Ok(()) => DexExecutionResult::Void,
                Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
            },
        )
    }

    pub(crate) fn fw_sqlite_set_transaction_successful(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(match self.sqlite_set_transaction_successful(invocation)? {
            Ok(()) => DexExecutionResult::Void,
            Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
        })
    }

    pub(crate) fn fw_sqlite_end_transaction(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(match self.sqlite_end_transaction(invocation)? {
            Ok(()) => DexExecutionResult::Void,
            Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
        })
    }

    pub(crate) fn fw_sqlite_in_transaction(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_in_transaction(invocation)
    }

    pub(crate) fn fw_sqlite_insert_content_values(
        &self,
        invocation: &DexInvocation,
    ) -> Option<i64> {
        self.sqlite_insert_content_values(invocation)
    }

    pub(crate) fn fw_sqlite_database_is_open(&self, invocation: &DexInvocation) -> Option<()> {
        sqlite_database_is_open(invocation)
    }

    pub(crate) fn fw_sqlite_database_version(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_database_version(invocation)
    }

    pub(crate) fn fw_sqlite_database_set_version(&self, invocation: &DexInvocation) -> Option<()> {
        self.sqlite_database_set_version(invocation)
    }

    pub(crate) fn fw_sqlite_database_int_configuration(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        sqlite_database_int_configuration(invocation)
    }

    pub(crate) fn fw_sqlite_database_compile_statement(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexValue> {
        self.sqlite_database_compile_statement(invocation)
    }

    pub(crate) fn fw_sqlite_database_raw_query(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(match self.sqlite_database_raw_query(invocation)? {
            Ok(value) => DexExecutionResult::Value(value),
            Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
        })
    }

    pub(crate) fn fw_sqlite_database_delete(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_delete_rows(invocation)
    }

    pub(crate) fn fw_sqlite_database_raw_query_with_factory(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(
            match self.sqlite_database_raw_query_with_factory(invocation)? {
                Ok(value) => DexExecutionResult::Value(value),
                Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
            },
        )
    }

    // cite: frameworks-base SQLiteProgram.java#bindString (a String argument may be a heap
    // String object as well as an interned string value)
    pub(crate) fn fw_sqlite_program_bind_string(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        let text = self.string_text(&invocation.arguments[2])?;
        self.write_sqlite_bind(
            &invocation.arguments[0],
            index,
            DexValue::String(std::rc::Rc::from(text)),
        )
        .then_some(())
    }

    pub(crate) fn fw_sqlite_program_bind_long(&self, invocation: &DexInvocation) -> Option<()> {
        self.sqlite_statement_bind_value(invocation, sqlite_statement_bind_long)
    }

    // cite: frameworks-base SQLiteProgram.java#bindBlob
    pub(crate) fn fw_sqlite_program_bind_blob(&self, invocation: &DexInvocation) -> Option<()> {
        if invocation.arguments.len() != 3 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        let DexValue::Int(index) = invocation.arguments[1] else {
            return None;
        };
        self.array_len(&invocation.arguments[2])?;
        self.write_sqlite_bind(
            &invocation.arguments[0],
            index,
            invocation.arguments[2].clone(),
        )
        .then_some(())
    }

    // cite: frameworks-base Cursor.java#getBlob
    pub(crate) fn fw_sqlite_cursor_blob(&self, invocation: &DexInvocation) -> Option<DexValue> {
        match self.sqlite_cursor_value(invocation)? {
            DexValue::Null => Some(DexValue::Null),
            value @ (DexValue::Object(_) | DexValue::Reference(_)) => {
                self.array_len(&value).map(|_| value)
            }
            _ => None,
        }
    }

    // cite: frameworks-base SQLiteDatabase.java#isWriteAheadLoggingEnabled
    pub(crate) fn fw_sqlite_database_wal_enabled(
        &self,
        invocation: &DexInvocation,
    ) -> Option<bool> {
        if invocation.arguments.len() != 1 || !dex_value_is_object_like(&invocation.arguments[0]) {
            return None;
        }
        self.sqlite_database_wal_enabled(&invocation.arguments[0])
    }

    pub(crate) fn fw_sqlite_program_bind_null(&self, invocation: &DexInvocation) -> Option<()> {
        self.sqlite_statement_bind_value(invocation, sqlite_statement_bind_null)
    }

    pub(crate) fn fw_sqlite_statement_clear_bindings(
        &self,
        invocation: &DexInvocation,
    ) -> Option<()> {
        self.sqlite_statement_clear_bindings(invocation)
    }

    pub(crate) fn fw_sqlite_statement_execute(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(match self.sqlite_statement_execute(invocation)? {
            Ok(()) => DexExecutionResult::Void,
            Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
        })
    }

    pub(crate) fn fw_sqlite_statement_execute_insert(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(match self.sqlite_statement_execute_insert(invocation)? {
            Ok(value) => DexExecutionResult::Value(DexValue::Long(value)),
            Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
        })
    }

    // cite: frameworks-base SQLiteStatement.java#executeUpdateDelete
    pub(crate) fn fw_sqlite_statement_execute_update_delete(
        &self,
        invocation: &DexInvocation,
    ) -> Option<DexExecutionResult> {
        Some(
            match self.sqlite_statement_execute_update_delete(invocation)? {
                Ok(value) => DexExecutionResult::Int(value),
                Err(error) => DexExecutionResult::Throw(self.sqlite_transaction_exception(error)),
            },
        )
    }

    pub(crate) fn fw_sqlite_cursor_constructor(&self, invocation: &DexInvocation) -> Option<()> {
        sqlite_cursor_constructor(invocation)
    }

    pub(crate) fn fw_sqlite_closable_close(&self, invocation: &DexInvocation) -> Option<()> {
        sqlite_statement_reference(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_column_count(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_cursor_column_count(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_column_name(
        &self,
        invocation: &DexInvocation,
    ) -> Option<String> {
        self.sqlite_cursor_column_name(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_column_index(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_cursor_column_index(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_close(&self, invocation: &DexInvocation) -> Option<()> {
        sqlite_cursor_reference(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_string(&self, invocation: &DexInvocation) -> Option<DexValue> {
        self.sqlite_cursor_string(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_int(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_cursor_int(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_long(&self, invocation: &DexInvocation) -> Option<i64> {
        self.sqlite_cursor_long(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_is_null(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_cursor_is_null(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_move_to_first(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_cursor_move_to_first(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_get_count(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_cursor_get_count(invocation)
    }

    pub(crate) fn fw_sqlite_cursor_move_to_next(&self, invocation: &DexInvocation) -> Option<i32> {
        self.sqlite_cursor_move_to_next(invocation)
    }
}
