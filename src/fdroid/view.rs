use std::cmp::Reverse;

use serde_json::{json, Value};

use crate::apk_signature::read_signers_of_all_schemes;
use crate::install::{self, InstalledPackageArtifact};
use crate::prefix::FenestraPrefix;

use super::choose::{self, localized_text, Choice};
use super::download::RemoteFile;
use super::entry::is_stale;
use super::images;
use super::store::{State, Store};
use super::{Failure, Folder};

const KNOWN_VULNERABILITY: &str = "KnownVuln";

pub(super) struct View<'a> {
    store: Store,
    state: State,
    installed: Vec<InstalledPackageArtifact>,
    folder: Folder,
    locale: &'a str,
    now: i64,
}

pub(super) struct Installed {
    pub(super) version_code: Option<i64>,
    pub(super) signers: Vec<String>,
}

impl Installed {
    pub(super) fn of(artifact: &InstalledPackageArtifact) -> Self {
        Self {
            version_code: artifact
                .version_code
                .as_deref()
                .and_then(|code| code.parse().ok()),
            signers: read_signers_of_all_schemes(&artifact.source_apk)
                .unwrap_or_default()
                .into_iter()
                .map(|signer| signer.certificate_sha256)
                .collect(),
        }
    }
}

impl<'a> View<'a> {
    pub(super) fn open(
        prefix: &FenestraPrefix,
        locale: &'a str,
        now: i64,
    ) -> Result<Self, Failure> {
        let folder = Folder::new(prefix);
        let (store, state) = Store::read(&folder.database())?;
        let installed = install::list_installed(prefix)
            .map_err(|error| Failure::disk(&prefix.apps_root(), error))?;
        Ok(Self {
            store,
            state,
            installed,
            folder,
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

    pub(super) fn info(&self, name: &str) -> Result<Value, Failure> {
        let package = self.store.package(name)?.ok_or_else(|| {
            Failure::new("not_found", format!("F-Droid has no app named `{name}`"))
        })?;
        let installed = self.installed(name);
        let choice = choose_for(&package, installed.as_ref());
        let metadata = &package["metadata"];
        let version = choice.version;
        let mut info = self.app(name, &package, &choice, installed.as_ref());
        for (field, value) in [
            (
                "description",
                json!(localized_text(&metadata["description"], self.locale)),
            ),
            (
                "whats_new",
                json!(localized_text(&version["whatsNew"], self.locale)),
            ),
            ("author", json!(metadata["authorName"].as_str())),
            ("web_site", json!(web_link(&metadata["webSite"]))),
            ("source_code", json!(web_link(&metadata["sourceCode"]))),
            ("issue_tracker", json!(web_link(&metadata["issueTracker"]))),
            ("anti_features", self.explained_anti_features(version)),
            ("permissions", json!(choose::permissions(version))),
            ("google_signs", json!(choose::google_signs(version))),
            ("screenshots", self.screenshots(&package)),
            ("versions", versions(&package, installed.as_ref())),
        ] {
            info[field] = value;
        }
        Ok(info)
    }

    pub(super) fn updates(&self) -> Result<Value, Failure> {
        let mut updates = Vec::new();
        for artifact in &self.installed {
            let name = &artifact.package_name;
            let Some(package) = self.store.package(name)? else {
                continue;
            };
            let installed = self.installed(name);
            let choice = choose_for(&package, installed.as_ref());
            if !is_update(&choice, installed.as_ref()) {
                continue;
            }
            let version = choice.version;
            updates.push(json!({
                "package": name,
                "label": self.label(name, &package),
                "installed_version_name": artifact.version_name,
                "installed_version_code": installed.as_ref().and_then(|installed| installed.version_code),
                "version_name": version["manifest"]["versionName"].as_str(),
                "version_code": choose::version_code(version),
                "download_size": version["file"]["size"].as_u64(),
                "whats_new": localized_text(&version["whatsNew"], self.locale),
                "known_vulnerability": installed
                    .as_ref()
                    .is_some_and(|installed| is_vulnerable(&package, installed)),
            }));
        }
        Ok(json!({ "index": self.index(), "updates": updates }))
    }

    fn explained_anti_features(&self, version: &Value) -> Value {
        choose::anti_features(version)
            .into_iter()
            .map(|id| {
                let name = &self.state.repo["antiFeatures"][id]["name"];
                json!({
                    "id": id,
                    "name": localized_text(name, self.locale).unwrap_or(id),
                    "reason": localized_text(&version["antiFeatures"][id], self.locale),
                })
            })
            .collect()
    }

    fn index(&self) -> Value {
        json!({
            "timestamp": self.state.timestamp,
            "stale": is_stale(self.state.timestamp, self.state.max_age_days, self.now),
        })
    }

    fn installed(&self, name: &str) -> Option<Installed> {
        self.installed
            .iter()
            .find(|artifact| artifact.package_name == name)
            .map(Installed::of)
    }

    fn path(&self, file: &RemoteFile) -> Option<String> {
        images::stored(&self.folder, file).map(|path| path.display().to_string())
    }

    fn screenshots(&self, package: &Value) -> Value {
        images::screenshots(package, self.locale)
            .iter()
            .map(|file| json!({ "id": file.sha256, "path": self.path(file) }))
            .collect()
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
            "icon": images::icon(package, self.locale).and_then(|file| self.path(&file)),
            "version_name": version["manifest"]["versionName"].as_str(),
            "version_code": choose::version_code(version),
            "download_size": version["file"]["size"].as_u64(),
            "updated": metadata["lastUpdated"].as_i64(),
            "license": metadata["license"].as_str(),
            "categories": choose::strings(&metadata["categories"]),
            "anti_features": choose::anti_features(version),
            "blocks": choice.blocks,
            "warnings": choose::warnings(version),
            "google_services": choose::google_services(version),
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

fn web_link(link: &Value) -> Option<&str> {
    link.as_str()
        .filter(|link| link.starts_with("https://") || link.starts_with("http://"))
}

fn versions(package: &Value, installed: Option<&Installed>) -> Value {
    let signers = installed.map(|installed| installed.signers.as_slice());
    let mut versions: Vec<&Value> = choose::versions(package).collect();
    versions.sort_by_key(|version| Reverse(choose::version_code(version)));
    versions
        .into_iter()
        .map(|version| {
            let manifest = &version["manifest"];
            json!({
                "version_name": manifest["versionName"].as_str(),
                "version_code": choose::version_code(version),
                "download_size": version["file"]["size"].as_u64(),
                "min_sdk": manifest["usesSdk"]["minSdkVersion"].as_i64(),
                "target_sdk": manifest["usesSdk"]["targetSdkVersion"].as_i64(),
                "abis": choose::strings(&manifest["nativecode"]),
                "signer_sha256": choose::strings(&manifest["signer"]["sha256"]),
                "channels": choose::strings(&version["releaseChannels"]),
                "blocks": choose::blocks(version, signers),
                "warnings": choose::warnings(version),
            })
        })
        .collect()
}

fn is_vulnerable(package: &Value, installed: &Installed) -> bool {
    choose::versions(package).any(|version| {
        choose::version_code(version) == installed.version_code
            && choose::is_signed_by(version, &installed.signers)
            && choose::anti_features(version).contains(&KNOWN_VULNERABILITY)
    })
}

fn is_update(choice: &Choice<'_>, installed: Option<&Installed>) -> bool {
    let installed = installed.and_then(|installed| installed.version_code);
    choice.blocks.is_empty()
        && installed.is_some_and(|installed| choose::version_code(choice.version) > Some(installed))
}
