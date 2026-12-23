use std::fs::File;
use std::io::BufReader;

use serde_json::{json, Map, Value};

use super::download::{self, Fetch, RemoteFile};
use super::entry::{Entry, JAR_LIMIT, JAR_NAME};
use super::store::Store;
use super::{Failure, Folder, Progress};

pub(super) fn refresh(
    folder: &Folder,
    fetch: Fetch<'_>,
    signer_sha256: &str,
    now: i64,
) -> Result<Value, Failure> {
    let _lock = folder.lock()?;
    let mut store = Store::open(&folder.database())?;
    let stored = store.state()?.map(|state| state.timestamp);

    let jar = download::to_memory(fetch, JAR_NAME, JAR_LIMIT)?;
    let entry = Entry::read(&jar, signer_sha256)?;
    let changed = entry.is_newer_than(stored, now)?;
    if changed {
        let mut progress = Progress::new();
        let diff = stored.and_then(|stored| entry.diff_from(stored));
        let merged = match diff {
            Some(diff) => apply_diff(folder, fetch, &mut store, &entry, diff, &mut progress)?,
            None => false,
        };
        if !merged {
            let (repo, packages) = load(folder, fetch, &entry.index, &mut progress)?;
            store.replace(&entry, repo, packages, &mut progress)?;
        }
    }
    Ok(json!({
        "timestamp": entry.timestamp,
        "packages": store.package_count()?,
        "changed": changed,
    }))
}

fn apply_diff(
    folder: &Folder,
    fetch: Fetch<'_>,
    store: &mut Store,
    entry: &Entry,
    diff: &RemoteFile,
    progress: &mut Progress,
) -> Result<bool, Failure> {
    match load(folder, fetch, diff, progress) {
        Ok((repo, packages)) => store.merge(entry, repo, packages, progress),
        Err(failure) if matches!(failure.code, "gone" | "hash_mismatch") => Ok(false),
        Err(failure) => Err(failure),
    }
}

fn load(
    folder: &Folder,
    fetch: Fetch<'_>,
    file: &RemoteFile,
    progress: &mut Progress,
) -> Result<(Value, Map<String, Value>), Failure> {
    let staged = download::to_staging(fetch, file, folder, progress)?;
    progress.report("check", 0, 1);
    let content = File::open(staged.path()).map_err(|error| Failure::disk(staged.path(), error))?;
    let mut index: Value = serde_json::from_reader(BufReader::new(content))
        .map_err(|error| unreadable(&error.to_string()))?;
    let Some(Value::Object(packages)) = index.get_mut("packages").map(Value::take) else {
        return Err(unreadable("it has no packages"));
    };
    let repo = index.get_mut("repo").map(Value::take).unwrap_or_default();
    Ok((repo, packages))
}

fn unreadable(detail: &str) -> Failure {
    Failure::new(
        "index_format",
        format!("F-Droid's list of apps cannot be read: {detail}"),
    )
}
