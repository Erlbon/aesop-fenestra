use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::error::{FenestraError, Result};
use crate::prefix::FenestraPrefix;

mod choose;
mod download;
mod entry;
mod https;
mod refresh;
mod store;
#[cfg(test)]
mod tests;

const USAGE: &str = "usage: aesopfenestra fdroid refresh";
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug)]
struct Failure {
    code: &'static str,
    message: String,
}

impl Failure {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    fn disk(path: &Path, error: impl std::fmt::Display) -> Self {
        Self::new(
            "disk",
            format!("failed to use `{}`: {error}", path.display()),
        )
    }

    fn usage(message: &str) -> Self {
        Self::new("usage", format!("{message}\n\n{USAGE}"))
    }
}

struct Folder {
    root: PathBuf,
}

impl Folder {
    fn new(prefix: &FenestraPrefix) -> Self {
        Self {
            root: prefix.root().join("fdroid"),
        }
    }

    fn database(&self) -> PathBuf {
        self.root.join("index.db")
    }

    fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }

    fn lock(&self) -> std::result::Result<File, Failure> {
        let staging = self.staging();
        fs::create_dir_all(&staging).map_err(|error| Failure::disk(&staging, error))?;
        let path = self.root.join("lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|error| Failure::disk(&path, error))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => Failure::new(
                "busy",
                "Aesop Fenestra is already getting something from F-Droid, try again when it is done",
            ),
            TryLockError::Error(error) => Failure::disk(&path, error),
        })?;
        remove_files(&staging).map_err(|error| Failure::disk(&staging, error))?;
        Ok(lock)
    }
}

fn remove_files(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        fs::remove_file(entry?.path())?;
    }
    Ok(())
}

struct Progress {
    step: &'static str,
    reported: Instant,
}

impl Progress {
    fn new() -> Self {
        Self {
            step: "",
            reported: Instant::now(),
        }
    }

    fn report(&mut self, step: &'static str, done: u64, total: u64) {
        if step == self.step && self.reported.elapsed() < PROGRESS_INTERVAL {
            return;
        }
        eprintln!(
            "{}",
            json!({ "progress": step, "done": done, "total": total })
        );
        self.step = step;
        self.reported = Instant::now();
    }
}

pub(crate) fn run(args: Vec<OsString>) -> Result<()> {
    match answer(args) {
        Ok(answer) => {
            println!("{answer}");
            Ok(())
        }
        Err(Failure { code, message }) => {
            println!(
                "{}",
                json!({ "error": { "code": code, "message": message } })
            );
            Err(FenestraError::new(message))
        }
    }
}

fn answer(args: Vec<OsString>) -> std::result::Result<Value, Failure> {
    let args: Vec<String> = args
        .into_iter()
        .map(OsString::into_string)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Failure::usage("an argument is not valid UTF-8"))?;
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let prefix =
        FenestraPrefix::default().map_err(|error| Failure::new("usage", error.to_string()))?;
    let folder = Folder::new(&prefix);
    let now = now_millis();

    match words.as_slice() {
        ["refresh"] => refresh::refresh(&folder, &https::get, entry::SIGNER_SHA256, now),
        _ => Err(Failure::usage("unknown fdroid command")),
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}
