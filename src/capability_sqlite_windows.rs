use std::ffi::CString;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, OpenFlags};

use crate::capability_fs::Directory;

static PROCESS_SQLITE_LOCK: Mutex<()> = Mutex::new(());

pub struct CapabilityConnection {
    connection: Option<Connection>,
    _directory: Directory,
}

impl CapabilityConnection {
    pub fn open(directory: Directory, database_leaf: CString) -> Result<Self, String> {
        let path = directory
            .leaf_host_path(&database_leaf)
            .map_err(|error| error.to_string())?;
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection =
            Connection::open_with_flags(&path, flags).map_err(|error| error.to_string())?;
        directory
            .leaf_host_path(&database_leaf)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            connection: Some(connection),
            _directory: directory,
        })
    }

    pub fn connection(&self) -> &Connection {
        self.connection
            .as_ref()
            .expect("capability SQLite connection remains open")
    }
}

impl Drop for CapabilityConnection {
    fn drop(&mut self) {
        let _guard = process_lock();
        self.connection.take();
    }
}

pub fn process_lock() -> MutexGuard<'static, ()> {
    PROCESS_SQLITE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static FIXTURE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn capability_connection_persists_rollback_journal_transactions() {
        let fixture = Fixture::new("rollback");
        let directory = Directory::open_ambient(&fixture.root).unwrap();
        {
            let connection =
                CapabilityConnection::open(directory.clone(), CString::new("app.db").unwrap())
                    .unwrap();
            connection
                .connection()
                .execute_batch(
                    "CREATE TABLE notes(value TEXT);
                     BEGIN;
                     INSERT INTO notes VALUES ('kept');
                     COMMIT;",
                )
                .unwrap();
        }
        let connection =
            CapabilityConnection::open(directory, CString::new("app.db").unwrap()).unwrap();
        let value: String = connection
            .connection()
            .query_row("SELECT value FROM notes", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "kept");
        assert!(fixture.root.join("app.db").is_file());
    }

    #[test]
    fn capability_connection_supports_wal_and_a_second_reader() {
        let fixture = Fixture::new("wal");
        let directory = Directory::open_ambient(&fixture.root).unwrap();
        let writer =
            CapabilityConnection::open(directory.clone(), CString::new("wal.db").unwrap()).unwrap();
        let mode: String = writer
            .connection()
            .query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        writer
            .connection()
            .execute_batch("CREATE TABLE t(v INTEGER); INSERT INTO t VALUES (7);")
            .unwrap();
        let reader =
            CapabilityConnection::open(directory, CString::new("wal.db").unwrap()).unwrap();
        let value: i64 = reader
            .connection()
            .query_row("SELECT v FROM t", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, 7);
    }

    #[test]
    fn capability_connection_pins_its_directory() {
        let fixture = Fixture::new("pinned");
        fs::create_dir(fixture.root.join("databases")).unwrap();
        let root = Directory::open_ambient(&fixture.root).unwrap();
        let (directory, leaf) = root
            .parent_directory_and_leaf(&[
                CString::new("databases").unwrap(),
                CString::new("app.db").unwrap(),
            ])
            .unwrap();
        let connection = CapabilityConnection::open(directory, leaf).unwrap();
        connection
            .connection()
            .execute_batch("CREATE TABLE t(v INTEGER);")
            .unwrap();

        assert!(fs::rename(fixture.root.join("databases"), fixture.root.join("moved")).is_err());
        assert!(fixture.root.join("databases/app.db").is_file());
    }

    #[test]
    #[ignore = "needs the symlink right (Developer Mode or an elevated shell): cargo test -- --ignored"]
    fn capability_connection_rejects_a_database_symlink() {
        let fixture = Fixture::new("symlink");
        fs::create_dir(fixture.root.join("outside")).unwrap();
        fs::write(fixture.root.join("outside/target.db"), b"").unwrap();
        std::os::windows::fs::symlink_file(
            fixture.root.join("outside/target.db"),
            fixture.root.join("app.db"),
        )
        .expect("symlink creation needs Developer Mode or an elevated shell");
        let directory = Directory::open_ambient(&fixture.root).unwrap();

        assert!(CapabilityConnection::open(directory, CString::new("app.db").unwrap()).is_err());
    }

    #[test]
    fn capability_connection_rejects_separator_injection() {
        let fixture = Fixture::new("injection");
        let directory = Directory::open_ambient(&fixture.root).unwrap();

        assert!(
            CapabilityConnection::open(directory, CString::new("..\\escape.db").unwrap()).is_err()
        );
    }

    struct Fixture {
        root: PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let sequence = FIXTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "aesopfenestra-capability-sqlite-{name}-{}-{sequence}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}
