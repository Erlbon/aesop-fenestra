use crate::framework::reachability::{holds, Holds, Pass};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::dex_interpreter::DexValue;

pub(crate) struct StorageState {
    pub(crate) sqlite_database_paths: HashMap<String, PathBuf>,
    pub(crate) sqlite_guest_database_paths:
        HashMap<String, crate::guest_filesystem::ResolvedGuestPath>,
    pub(crate) sqlite_cursors: HashMap<String, SqliteCursorState>,
    // cite: frameworks-base SQLiteProgram.java#bindString, bindLong
    pub(crate) sqlite_bind_values: HashMap<(String, usize), DexValue>,
    // cite: frameworks-base SQLiteStatement.java#SQLiteStatement
    // cite: frameworks-base SQLiteProgram.java#mSql
    pub(crate) sqlite_statement_sql: HashMap<String, String>,
    pub(crate) sqlite_statement_database: HashMap<String, DexValue>,
    // cite: frameworks-base SQLiteOpenHelper.java#getDatabaseLocked, mDatabase
    pub(crate) sqlite_open_helpers_opened: HashSet<String>,
    pub(crate) shared_preferences_entries: HashMap<(String, String), DexValue>,
    pub(crate) shared_preferences_storage_kinds:
        HashMap<String, crate::guest_filesystem::PrivateStorageKind>,
    pub(crate) shared_preferences_editors: HashMap<String, SharedPreferencesEditorState>,
    pub(crate) context_storage_kinds: HashMap<String, crate::guest_filesystem::PrivateStorageKind>,
}

impl StorageState {
    pub(crate) fn new() -> Self {
        Self {
            sqlite_database_paths: HashMap::new(),
            sqlite_guest_database_paths: HashMap::new(),
            sqlite_cursors: HashMap::new(),
            sqlite_bind_values: HashMap::new(),
            sqlite_statement_sql: HashMap::new(),
            sqlite_statement_database: HashMap::new(),
            sqlite_open_helpers_opened: HashSet::new(),
            shared_preferences_entries: HashMap::new(),
            shared_preferences_storage_kinds: HashMap::new(),
            shared_preferences_editors: HashMap::new(),
            context_storage_kinds: HashMap::new(),
        }
    }
}

// cite: frameworks-base SQLiteConnectionPool.java#mAvailablePrimaryConnection, setMaxConnectionPoolSizeLocked
pub(crate) struct SqliteSessionPool {
    pub(crate) sessions: RefCell<HashMap<SqliteSessionKey, RuntimeSqliteSession>>,
    pub(crate) primary_connections: RefCell<HashMap<String, RuntimeSqliteConnection>>,
}

impl SqliteSessionPool {
    pub(crate) fn new() -> Self {
        Self {
            sessions: RefCell::new(HashMap::new()),
            primary_connections: RefCell::new(HashMap::new()),
        }
    }

    pub(crate) fn evict_database(&self, database_key: &str) {
        self.sessions
            .borrow_mut()
            .retain(|session, _| session.database != database_key);
        self.primary_connections.borrow_mut().remove(database_key);
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct SqliteSessionKey {
    pub(crate) database: String,
    pub(crate) thread: String,
}

pub(crate) struct RuntimeSqliteSession {
    pub(crate) transaction: Option<SqliteTransactionState>,
}

pub(crate) enum RuntimeSqliteConnection {
    #[cfg(not(target_os = "emscripten"))]
    Guest(crate::capability_sqlite::CapabilityConnection),
    #[cfg(target_os = "emscripten")]
    Browser {
        connection: std::mem::ManuallyDrop<rusqlite::Connection>,
        path: BrowserSqlitePath,
    },
    #[cfg(test)]
    Host(rusqlite::Connection),
}

#[cfg(target_os = "emscripten")]
pub(crate) struct BrowserSqlitePath {
    pub(crate) host_path: PathBuf,
    pub(crate) _resolved: crate::guest_filesystem::ResolvedGuestPath,
    pub(crate) parent: crate::capability_fs::Directory,
    pub(crate) leaf: std::ffi::CString,
    pub(crate) parent_identity: crate::capability_fs::FileIdentity,
    pub(crate) database_identity: crate::capability_fs::FileIdentity,
}

impl RuntimeSqliteConnection {
    pub(crate) fn connection(&self) -> &rusqlite::Connection {
        match self {
            #[cfg(not(target_os = "emscripten"))]
            Self::Guest(connection) => connection.connection(),
            #[cfg(target_os = "emscripten")]
            Self::Browser { connection, .. } => connection,
            #[cfg(test)]
            Self::Host(connection) => connection,
        }
    }

    #[cfg(target_os = "emscripten")]
    pub(crate) fn validate_path(&self) -> std::io::Result<()> {
        match self {
            Self::Browser { path, .. } => path.validate(),
            #[cfg(test)]
            Self::Host(_) => Ok(()),
        }
    }

    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn validate_path(&self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Drop for RuntimeSqliteConnection {
    fn drop(&mut self) {
        #[cfg(target_os = "emscripten")]
        match self {
            Self::Browser { connection, path } => match path.validate() {
                Ok(()) => unsafe { std::mem::ManuallyDrop::drop(connection) },
                Err(error) => {
                    eprintln!("SQLite browser connection retained after capability validation failed\n  error: {error}");
                }
            },
            #[cfg(test)]
            Self::Host(_) => {}
        }
    }
}

pub(crate) struct SqliteTransactionState {
    frames: Vec<SqliteTransactionFrame>,
}

struct SqliteTransactionFrame {
    marked_successful: bool,
    child_failed: bool,
}

pub(crate) enum SqliteTransactionEnd {
    Nested,
    Commit,
    Rollback,
}

pub(crate) enum SqliteTransactionError {
    IllegalState(&'static str),
    Database(String),
    Unsupported(&'static str),
}

pub(crate) const SQLITE_NO_TRANSACTION_MESSAGE: &str =
    "Cannot perform this operation because there is no current transaction.";
pub(crate) const SQLITE_ALREADY_SUCCESSFUL_MESSAGE: &str = "Cannot perform this operation because the transaction has already been marked successful.  The only thing you can do now is call endTransaction().";
pub(crate) const SQLITE_CONNECTION_WAIT_MESSAGE: &str = "SQLite connection-pool waiting across guest threads is not implemented yet\nnext missing primitive: SQLite connection-pool guest-thread waiting";

impl SqliteTransactionState {
    pub(crate) fn new() -> Self {
        Self {
            frames: vec![SqliteTransactionFrame {
                marked_successful: false,
                child_failed: false,
            }],
        }
    }

    pub(crate) fn begin_nested(&mut self) -> std::result::Result<(), SqliteTransactionError> {
        // cite: frameworks-base SQLiteSession.java#beginTransaction, beginTransactionUnchecked, throwIfTransactionMarkedSuccessful, Transaction
        if self
            .frames
            .last()
            .is_some_and(|frame| frame.marked_successful)
        {
            return Err(SqliteTransactionError::IllegalState(
                SQLITE_ALREADY_SUCCESSFUL_MESSAGE,
            ));
        }
        self.frames.push(SqliteTransactionFrame {
            marked_successful: false,
            child_failed: false,
        });
        Ok(())
    }

    pub(crate) fn mark_successful(&mut self) -> std::result::Result<(), SqliteTransactionError> {
        // cite: frameworks-base SQLiteSession.java#setTransactionSuccessful, throwIfNoTransaction, throwIfTransactionMarkedSuccessful
        let Some(frame) = self.frames.last_mut() else {
            return Err(SqliteTransactionError::IllegalState(
                SQLITE_NO_TRANSACTION_MESSAGE,
            ));
        };
        if frame.marked_successful {
            return Err(SqliteTransactionError::IllegalState(
                SQLITE_ALREADY_SUCCESSFUL_MESSAGE,
            ));
        }
        frame.marked_successful = true;
        Ok(())
    }

    pub(crate) fn end(
        &mut self,
    ) -> std::result::Result<SqliteTransactionEnd, SqliteTransactionError> {
        // cite: frameworks-base SQLiteSession.java#endTransaction, endTransactionUnchecked, throwIfNoTransaction, Transaction
        let Some(frame) = self.frames.pop() else {
            return Err(SqliteTransactionError::IllegalState(
                SQLITE_NO_TRANSACTION_MESSAGE,
            ));
        };
        let successful = frame.marked_successful && !frame.child_failed;
        if let Some(parent) = self.frames.last_mut() {
            if !successful {
                parent.child_failed = true;
            }
            return Ok(SqliteTransactionEnd::Nested);
        }
        if successful {
            Ok(SqliteTransactionEnd::Commit)
        } else {
            Ok(SqliteTransactionEnd::Rollback)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SqliteCursorState {
    pub(crate) columns: Vec<String>,
    pub(crate) rows: Vec<Vec<DexValue>>,
    pub(crate) position: isize,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SharedPreferencesEditorState {
    pub(crate) preferences_key: String,
    pub(crate) clear_first: bool,
    pub(crate) changes: Vec<SharedPreferencesEditorChange>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SharedPreferencesEditorChange {
    Put { key: String, value: DexValue },
    Remove { key: String },
}

holds!(SqliteCursorState { rows; columns, position });
holds!(SharedPreferencesEditorState { preferences_key, changes; clear_first });

impl Holds for SharedPreferencesEditorChange {
    fn held(&self, numbers: &mut Vec<u64>) {
        match self {
            Self::Put { key: _, value } => value.held(numbers),
            Self::Remove { key: _ } => {}
        }
    }
}

impl StorageState {
    pub(crate) fn visit(&mut self, pass: &mut Pass<'_>) {
        let Self {
            sqlite_database_paths,
            sqlite_guest_database_paths,
            sqlite_cursors,
            sqlite_bind_values,
            sqlite_statement_sql,
            sqlite_statement_database,
            sqlite_open_helpers_opened,
            shared_preferences_entries,
            shared_preferences_storage_kinds: _,
            shared_preferences_editors,
            context_storage_kinds,
        } = self;
        pass.owned_plain(sqlite_database_paths);
        pass.owned_plain(sqlite_guest_database_paths);
        pass.owned(sqlite_cursors);
        pass.owned(sqlite_bind_values);
        pass.owned_plain(sqlite_statement_sql);
        pass.owned(sqlite_statement_database);
        pass.owned_keys(sqlite_open_helpers_opened);
        pass.roots(shared_preferences_entries);
        pass.owned(shared_preferences_editors);
        pass.owned_plain(context_storage_kinds);
    }
}
