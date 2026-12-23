use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::cli::{take_flag, take_option};
use crate::error::{FenestraError, Result};
use crate::prefix::FenestraPrefix;

mod choose;
mod download;
mod entry;
mod get;
mod https;
mod images;
mod refresh;
mod store;
#[cfg(test)]
mod tests;
mod view;

use choose::DEFAULT_LOCALE;
use view::View;

pub(crate) const USAGE: &str =
    "fdroid refresh | search [words] [--locale tag] [--limit n] [--offset n] | info <package> [--locale tag] | updates [--locale tag] | get <package> [--version-code n] | images <package>... [--screenshots] [--locale tag]";
const DEFAULT_LIMIT: usize = 50;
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

    fn json(&self) -> Value {
        json!({ "code": self.code, "message": self.message })
    }

    fn usage(message: &str) -> Self {
        Self::new("usage", format!("{message}, use: {USAGE}"))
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

    fn images(&self) -> PathBuf {
        self.root.join("images")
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
    quiet: bool,
}

impl Progress {
    fn new() -> Self {
        Self {
            step: "",
            reported: Instant::now(),
            quiet: false,
        }
    }

    fn silent() -> Self {
        Self {
            quiet: true,
            ..Self::new()
        }
    }

    fn report(&mut self, step: &'static str, done: u64, total: u64) {
        if self.quiet || (step == self.step && self.reported.elapsed() < PROGRESS_INTERVAL) {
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
        Err(failure) => {
            println!("{}", json!({ "error": failure.json() }));
            Err(FenestraError::new(failure.message))
        }
    }
}

fn answer(mut args: Vec<OsString>) -> std::result::Result<Value, Failure> {
    let literal = split_literal(&mut args);
    let locale = option(&mut args, "--locale")?.unwrap_or_else(|| DEFAULT_LOCALE.to_owned());
    let limit = number(&mut args, "--limit", DEFAULT_LIMIT)?;
    let offset = number(&mut args, "--offset", 0)?;
    let version_code = option(&mut args, "--version-code")?
        .map(|code| {
            code.parse::<i64>()
                .map_err(|_| Failure::usage("--version-code is not a number"))
        })
        .transpose()?;
    let screenshots = take_flag(&mut args, "--screenshots");
    args.extend(literal);
    let words: Vec<String> = args
        .into_iter()
        .map(OsString::into_string)
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| Failure::usage("an argument is not valid UTF-8"))?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let prefix =
        FenestraPrefix::default().map_err(|error| Failure::new("usage", error.to_string()))?;
    let now = now_millis();

    match words.as_slice() {
        ["refresh"] => refresh::refresh(
            &Folder::new(&prefix),
            &https::get,
            entry::SIGNER_SHA256,
            now,
        ),
        ["search", words @ ..] => {
            View::open(&prefix, &locale, now)?.search(&words.join(" "), limit, offset)
        }
        ["info", name] => View::open(&prefix, &locale, now)?.info(name),
        ["updates"] => View::open(&prefix, &locale, now)?.updates(),
        ["get", name] => get::get(&prefix, &https::get, name, version_code, &locale, now),
        ["images", names @ ..] if !names.is_empty() => images::images(
            &Folder::new(&prefix),
            &https::get,
            names,
            screenshots,
            &locale,
        ),
        _ => Err(Failure::usage("unknown fdroid command")),
    }
}

fn split_literal(args: &mut Vec<OsString>) -> Vec<OsString> {
    let Some(position) = args.iter().position(|arg| arg == "--") else {
        return Vec::new();
    };
    let literal = args.split_off(position + 1);
    args.pop();
    literal
}

fn option(args: &mut Vec<OsString>, name: &str) -> std::result::Result<Option<String>, Failure> {
    take_option(args, name).map_err(|error| Failure::usage(&error.to_string()))
}

fn number(
    args: &mut Vec<OsString>,
    name: &str,
    default: usize,
) -> std::result::Result<usize, Failure> {
    match option(args, name)? {
        Some(value) => value
            .parse()
            .map_err(|_| Failure::usage(&format!("{name} is not a number"))),
        None => Ok(default),
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}
