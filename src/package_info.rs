use std::path::Path;

use serde_json::{json, Value};

use crate::apk::ApkArchive;
use crate::apk_signature;
use crate::error::{Result, WinedroidError};
use crate::install;
use crate::manifest::{self, AndroidManifest};
use crate::prefix::WinedroidPrefix;
use crate::resource_table::{ResourceResolutionConfig, ResourceTable};

pub struct ApkMetadata {
    pub manifest: AndroidManifest,
    pub resources: Option<ResourceTable>,
}

pub fn read_apk_metadata(apk_path: &Path) -> Result<ApkMetadata> {
    let mut archive = ApkArchive::open(apk_path)?;
    let manifest = manifest::parse_manifest(&archive.read_required_file("AndroidManifest.xml")?)?;
    let resources = archive
        .read_optional_file("resources.arsc")?
        .map(ResourceTable::parse)
        .transpose()?;

    Ok(ApkMetadata {
        manifest,
        resources,
    })
}

impl ApkMetadata {
    pub fn label(&self, fallback: &str) -> String {
        if let Some(text) = self
            .manifest
            .application_label_text
            .as_deref()
            .filter(|text| !text.is_empty())
        {
            return text.to_owned();
        }

        let resolved = self
            .manifest
            .application_label
            .zip(self.resources.as_ref())
            .and_then(|(id, table)| {
                table
                    .resolve_string_for_config(id, ResourceResolutionConfig::default())
                    .ok()
                    .flatten()
            })
            .map(|string| string.value)
            .filter(|text| !text.is_empty());

        resolved.unwrap_or_else(|| fallback.to_owned())
    }
}

pub fn installed_json(prefix: &WinedroidPrefix) -> Result<Value> {
    let mut apps = Vec::new();
    for artifact in install::list_installed(prefix)? {
        let label = read_apk_metadata(&artifact.source_apk).map_or_else(
            |_| artifact.package_name.clone(),
            |metadata| metadata.label(&artifact.package_name),
        );
        apps.push(json!({
            "package": artifact.package_name,
            "label": label,
            "version_name": artifact.version_name,
            "version_code": version_code_value(artifact.version_code.as_deref()),
            "launch_activity": artifact.launch_activity,
            "source_size": artifact.source_size,
            "data_size": install::data_size(prefix, &artifact.package_name)?,
        }));
    }

    Ok(Value::Array(apps))
}

pub fn inspect_json(apk_path: &Path) -> Result<Value> {
    let metadata = read_apk_metadata(apk_path)?;
    let package = metadata
        .manifest
        .package_name
        .clone()
        .ok_or_else(|| WinedroidError::new("manifest does not declare a package name"))?;
    let signer = apk_signature::read_signer(apk_path)?;
    let source_size = std::fs::metadata(apk_path)
        .map_err(|error| {
            WinedroidError::with_source(
                format!("failed to read APK size `{}`", apk_path.display()),
                error,
            )
        })?
        .len();

    Ok(json!({
        "package": package,
        "label": metadata.label(&package),
        "version_name": metadata.manifest.version_name,
        "version_code": version_code_value(metadata.manifest.version_code.as_deref()),
        "launch_activity": metadata.manifest.single_launch_activity().ok(),
        "source_size": source_size,
        "signer_sha256": signer.as_ref().map(|signer| signer.certificate_sha256.clone()),
        "signer_scheme": signer.as_ref().map(|signer| signer.scheme),
    }))
}

fn version_code_value(code: Option<&str>) -> Value {
    match code {
        Some(text) => match text.parse::<i64>() {
            Ok(number) => json!(number),
            Err(_) => json!(text),
        },
        None => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_code_is_a_number_when_it_is_one() {
        assert_eq!(version_code_value(Some("53")), json!(53));
        assert_eq!(version_code_value(Some("x1")), json!("x1"));
        assert_eq!(version_code_value(None), Value::Null);
    }

    #[test]
    fn literal_label_text_wins_and_empty_falls_back_to_the_package() {
        let mut metadata = ApkMetadata {
            manifest: AndroidManifest::default(),
            resources: None,
        };
        assert_eq!(metadata.label("org.example.app"), "org.example.app");

        metadata.manifest.application_label_text = Some("Example".to_owned());
        assert_eq!(metadata.label("org.example.app"), "Example");

        metadata.manifest.application_label_text = Some(String::new());
        assert_eq!(metadata.label("org.example.app"), "org.example.app");
    }
}
