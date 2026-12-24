use serde_json::{json, Value};

use crate::apk_signature::read_signers_of_all_schemes;
use crate::inspect::inspect_apk;
use crate::install::{install_apk, list_installed};
use crate::prefix::FenestraPrefix;

use super::choose::{self, allowed_signers, localized_text};
use super::download::{self, Fetch, RemoteFile};
use super::entry::is_stale;
use super::store::Store;
use super::view::Installed;
use super::{Failure, Folder, Progress};

const GOOGLE_PLAY_SERVICES_VERSION: &str = "com.google.android.gms.version";

pub(super) fn get(
    prefix: &FenestraPrefix,
    fetch: Fetch<'_>,
    name: &str,
    wanted: Option<i64>,
    locale: &str,
    now: i64,
) -> Result<Value, Failure> {
    let folder = Folder::new(prefix);
    let _lock = folder.lock()?;
    let (store, state) = Store::read(&folder.database())?;
    if is_stale(state.timestamp, state.max_age_days, now) {
        return Err(Failure::new(
            "index_stale",
            format!(
                "the list of apps is more than {} days old, refresh it first",
                state.max_age_days
            ),
        ));
    }
    let package = store
        .package(name)?
        .ok_or_else(|| Failure::new("not_found", format!("F-Droid has no app named `{name}`")))?;
    let installed = list_installed(prefix)
        .map_err(|error| Failure::disk(&prefix.apps_root(), error))?
        .iter()
        .find(|artifact| artifact.package_name == name)
        .map(Installed::of);
    let version = pick(&package, name, installed.as_ref(), wanted)?;
    let index_format = |detail: &str| {
        Failure::new(
            "index_format",
            format!("F-Droid's entry for `{name}` is unusable: {detail}"),
        )
    };
    let code = choose::version_code(version).ok_or_else(|| index_format("no version code"))?;
    if let Some(Installed {
        version_code: Some(installed),
        ..
    }) = &installed
    {
        if *installed > code {
            return Err(Failure::new(
                "downgrade",
                format!("version {installed} is installed, older version {code} is refused"),
            ));
        }
    }
    let file = RemoteFile::from_json(&version["file"]).ok_or_else(|| index_format("no file"))?;

    let mut progress = Progress::new();
    let staged = download::to_staging(fetch, &file, &folder, &mut progress)?;

    progress.report("check", 0, 1);
    let mismatch = |detail: String| {
        Failure::new(
            "apk_mismatch",
            format!("the file F-Droid gave is not the app asked for: {detail}"),
        )
    };
    let report = inspect_apk(staged.path()).map_err(|error| mismatch(error.to_string()))?;
    if report.package_name() != Some(name) {
        return Err(mismatch(format!(
            "it is `{}`",
            report.package_name().unwrap_or("nothing")
        )));
    }
    if report.version_code().and_then(|found| found.parse().ok()) != Some(code) {
        return Err(mismatch(format!(
            "it is version {}, not {code}",
            report.version_code().unwrap_or("none")
        )));
    }
    let signers: Vec<String> = read_signers_of_all_schemes(staged.path())
        .map_err(|error| mismatch(error.to_string()))?
        .into_iter()
        .map(|signer| signer.certificate_sha256)
        .collect();
    let listed = choose::strings(&version["manifest"]["signer"]["sha256"]);
    let Some(signer) = signers
        .iter()
        .find(|signer| listed.contains(&signer.as_str()))
    else {
        return Err(Failure::new(
            "signer_mismatch",
            "the app is not signed by a key that F-Droid lists for it",
        ));
    };
    if let Some(installed) = &installed {
        if !signers.iter().any(|new| installed.signers.contains(new)) {
            return Err(Failure::new(
                "signer_mismatch",
                "the installed app was signed by another key than the new one",
            ));
        }
    }
    report
        .single_launch_activity()
        .map_err(|error| Failure::new("no_launcher", error.to_string()))?;

    progress.report("install", 0, 1);
    install_apk(prefix, staged.path(), &report)
        .map_err(|error| Failure::new("install_failed", error.to_string()))?;

    let uses_google = report
        .manifest()
        .application_meta_data
        .iter()
        .any(|entry| entry.name == GOOGLE_PLAY_SERVICES_VERSION);
    let installed_code = installed.and_then(|installed| installed.version_code);
    Ok(json!({
        "package": name,
        "label": localized_text(&package["metadata"]["name"], locale).unwrap_or(name),
        "version_name": version["manifest"]["versionName"].as_str(),
        "version_code": code,
        "updated_from": installed_code,
        "changed": installed_code != Some(code),
        "signer_sha256": signer,
        "google_services": if uses_google { "possible" } else { choose::google_services(version) },
    }))
}

fn pick<'a>(
    package: &'a Value,
    name: &str,
    installed: Option<&Installed>,
    wanted: Option<i64>,
) -> Result<&'a Value, Failure> {
    let signers = installed.map(|installed| installed.signers.as_slice());
    let (version, blocks) = match wanted {
        Some(code) => {
            let version = choose::versions(package)
                .find(|version| choose::version_code(version) == Some(code))
                .ok_or_else(|| {
                    Failure::new(
                        "not_found",
                        format!("F-Droid has no version {code} of `{name}`"),
                    )
                })?;
            let allowed = allowed_signers(package, signers);
            (version, choose::blocks(version, allowed.as_deref()))
        }
        None => {
            let choice = choose::choose(package, signers);
            (choice.version, choice.blocks)
        }
    };
    if blocks.contains(&"no_version") {
        Err(Failure::new(
            "not_found",
            format!("F-Droid lists no version of `{name}`"),
        ))
    } else if blocks.contains(&"other_signer") {
        Err(Failure::new(
            "signer_mismatch",
            format!("the installed `{name}` was signed by a key that F-Droid does not list"),
        ))
    } else if !blocks.is_empty() {
        Err(Failure::new(
            "incompatible",
            format!(
                "the version of `{name}` offered cannot be used here: {}",
                blocks.join(", ")
            ),
        ))
    } else {
        Ok(version)
    }
}
