use std::fs;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::choose::localized;
use super::download::{self, Fetch, RemoteFile};
use super::store::Store;
use super::{Failure, Folder, Progress};

const SCREENS: [&str; 5] = ["phone", "sevenInch", "tenInch", "tv", "wear"];

pub(super) fn icon(package: &Value, locale: &str) -> Option<RemoteFile> {
    RemoteFile::from_json(localized(&package["metadata"]["icon"], locale)?)
}

pub(super) fn screenshots(package: &Value, locale: &str) -> Vec<RemoteFile> {
    let screenshots = &package["metadata"]["screenshots"];
    SCREENS
        .iter()
        .find_map(|screen| localized(&screenshots[screen], locale)?.as_array())
        .into_iter()
        .flatten()
        .filter_map(RemoteFile::from_json)
        .collect()
}

pub(super) fn stored(folder: &Folder, file: &RemoteFile) -> Option<PathBuf> {
    let path = folder.images().join(file.stored_name());
    path.is_file().then_some(path)
}

pub(super) fn images(
    folder: &Folder,
    fetch: Fetch<'_>,
    packages: &[&str],
    with_screenshots: bool,
    locale: &str,
) -> Result<Value, Failure> {
    let _lock = folder.lock()?;
    let (store, _) = Store::read(&folder.database())?;
    let mut wanted = Vec::new();
    let mut failed = Vec::new();
    for name in packages {
        let Some(package) = store.package(name)? else {
            let failure = Failure::new("not_found", format!("F-Droid has no app named `{name}`"));
            failed.push(
                json!({ "package": name, "kind": null, "id": null, "error": failure.json() }),
            );
            continue;
        };
        wanted.extend(icon(&package, locale).map(|file| (*name, "icon", file)));
        if with_screenshots {
            wanted.extend(
                screenshots(&package, locale)
                    .into_iter()
                    .map(|file| (*name, "screenshot", file)),
            );
        }
    }

    let images_folder = folder.images();
    fs::create_dir_all(&images_folder).map_err(|error| Failure::disk(&images_folder, error))?;
    let mut progress = Progress::new();
    let total = wanted.len() as u64;
    let mut images = Vec::new();
    for (done, (package, kind, file)) in (0..).zip(wanted) {
        progress.report("download", done, total);
        match store_one(folder, fetch, &file) {
            Ok(path) => images.push(json!({
                "package": package,
                "kind": kind,
                "id": file.sha256,
                "path": path.display().to_string(),
            })),
            Err(failure) => failed.push(json!({
                "package": package,
                "kind": kind,
                "id": file.sha256,
                "error": failure.json(),
            })),
        }
    }
    progress.report("download", total, total);
    Ok(json!({ "images": images, "failed": failed }))
}

fn store_one(folder: &Folder, fetch: Fetch<'_>, file: &RemoteFile) -> Result<PathBuf, Failure> {
    if let Some(path) = stored(folder, file) {
        return Ok(path);
    }
    let staged = download::to_staging(fetch, file, folder, &mut Progress::silent())?;
    let path = folder.images().join(file.stored_name());
    fs::rename(staged.path(), &path).map_err(|error| Failure::disk(&path, error))?;
    Ok(path)
}
