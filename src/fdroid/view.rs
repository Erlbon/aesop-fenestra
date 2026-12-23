use serde_json::{json, Value};

use crate::apk_signature::read_signers_of_all_schemes;
use crate::install::{self, InstalledPackageArtifact};
use crate::prefix::FenestraPrefix;

use super::choose::{self, localized_text, Choice};
use super::entry::is_stale;
use super::store::{State, Store};
use super::{Failure, Folder};

pub(super) struct View<'a> {
    store: Store,
    state: State,
    installed: Vec<InstalledPackageArtifact>,
    locale: &'a str,
    now: i64,
}

struct Installed {
    version_code: Option<i64>,
    signers: Vec<String>,
}

impl<'a> View<'a> {
    pub(super) fn open(
        prefix: &FenestraPrefix,
        locale: &'a str,
        now: i64,
    ) -> Result<Self, Failure> {
        let (store, state) = Store::read(&Folder::new(prefix).database())?;
        let installed = install::list_installed(prefix)
            .map_err(|error| Failure::disk(&prefix.apps_root(), error))?;
        Ok(Self {
            store,
            state,
            installed,
            locale,
            now,
        })
    }

    pub(super) fn search(
        &self,
        query: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Value, Failure> {
        let found = self.store.find(query, self.locale)?;
        let mut apps = Vec::new();
        for name in found.iter().skip(offset).take(limit) {
            if let Some(package) = self.store.package(name)? {
                let installed = self.installed(name);
                let choice = choose_for(&package, installed.as_ref());
                apps.push(self.app(name, &package, &choice, installed.as_ref()));
            }
        }
        Ok(json!({ "index": self.index(), "total": found.len(), "apps": apps }))
    }

    fn index(&self) -> Value {
        json!({
            "timestamp": self.state.timestamp,
            "stale": is_stale(self.state.timestamp, self.state.max_age_days, self.now),
        })
    }

    fn installed(&self, name: &str) -> Option<Installed> {
        let artifact = self
            .installed
            .iter()
            .find(|artifact| artifact.package_name == name)?;
        Some(Installed {
            version_code: artifact
                .version_code
                .as_deref()
                .and_then(|code| code.parse().ok()),
            signers: read_signers_of_all_schemes(&artifact.source_apk)
                .unwrap_or_default()
                .into_iter()
                .map(|signer| signer.certificate_sha256)
                .collect(),
        })
    }

    fn app(
        &self,
        name: &str,
        package: &Value,
        choice: &Choice<'_>,
        installed: Option<&Installed>,
    ) -> Value {
        let metadata = &package["metadata"];
        let version = choice.version;
        json!({
            "package": name,
            "label": self.label(name, package),
            "summary": localized_text(&metadata["summary"], self.locale),
            "icon": null,
            "version_name": version["manifest"]["versionName"].as_str(),
            "version_code": choose::version_code(version),
            "download_size": version["file"]["size"].as_u64(),
            "updated": metadata["lastUpdated"].as_i64(),
            "license": metadata["license"].as_str(),
            "categories": choose::strings(&metadata["categories"]),
            "anti_features": choose::anti_features(version),
            "blocks": choice.blocks,
            "warnings": choose::warnings(version),
            "google_services": if choose::google_signs(version).is_empty() {
                "none_found"
            } else {
                "possible"
            },
            "installed_version_code": installed.and_then(|installed| installed.version_code),
            "update": is_update(choice, installed),
        })
    }

    fn label<'t>(&self, name: &'t str, package: &'t Value) -> &'t str {
        localized_text(&package["metadata"]["name"], self.locale).unwrap_or(name)
    }
}

fn choose_for<'a>(package: &'a Value, installed: Option<&Installed>) -> Choice<'a> {
    choose::choose(
        package,
        installed.map(|installed| installed.signers.as_slice()),
    )
}

fn is_update(choice: &Choice<'_>, installed: Option<&Installed>) -> bool {
    let installed = installed.and_then(|installed| installed.version_code);
    choice.blocks.is_empty()
        && installed.is_some_and(|installed| choose::version_code(choice.version) > Some(installed))
}
