use std::cmp::Reverse;

use serde_json::Value;

use crate::framework::constants::BOOTSTRAP_ANDROID_SDK_INT;

pub(super) const DEFAULT_LOCALE: &str = "en-US";
const SUPPORTED_ABI: &str = "x86_64";
const GOOGLE_PERMISSIONS: [&str; 2] = ["com.google.android.", "com.android.vending."];
const GOOGLE_ANTI_FEATURE: &str = "NonFreeDep";
static NO_VERSION: Value = Value::Null;

pub(super) fn language(locale: &str) -> String {
    locale
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(super) fn languages(locale: &str) -> [String; 2] {
    let language = language(locale);
    let related = if language == "nb" {
        "no".to_owned()
    } else {
        language.clone()
    };
    [language, related]
}

pub(super) fn localized<'a>(texts: &'a Value, locale: &str) -> Option<&'a Value> {
    let texts = texts.as_object()?;
    let in_language = |wanted: &str| {
        texts
            .iter()
            .find(|(tag, _)| language(tag) == wanted)
            .map(|(_, text)| text)
    };
    texts
        .get(locale)
        .or_else(|| {
            languages(locale)
                .iter()
                .find_map(|wanted| in_language(wanted))
        })
        .or_else(|| texts.get(DEFAULT_LOCALE))
        .or_else(|| in_language("en"))
        .or_else(|| texts.values().next())
}

pub(super) fn localized_text<'a>(texts: &'a Value, locale: &str) -> Option<&'a str> {
    localized(texts, locale)?.as_str()
}

pub(super) struct Choice<'a> {
    pub(super) version: &'a Value,
    pub(super) blocks: Vec<&'static str>,
}

pub(super) fn allowed_signers(
    package: &Value,
    installed: Option<&[String]>,
) -> Option<Vec<String>> {
    installed.map(<[String]>::to_vec).or_else(|| {
        package["metadata"]["preferredSigner"]
            .as_str()
            .map(|signer| vec![signer.to_owned()])
    })
}

pub(super) fn choose<'a>(package: &'a Value, installed: Option<&[String]>) -> Choice<'a> {
    let signers = allowed_signers(package, installed);
    versions(package)
        .map(|version| {
            let mut blocks = blocks(version, signers.as_deref());
            if !strings(&version["releaseChannels"]).is_empty() {
                blocks.push("beta");
            }
            Choice { version, blocks }
        })
        .min_by_key(|choice| {
            (
                choice.blocks.len(),
                !fits_abi(choice.version),
                Reverse(version_code(choice.version)),
            )
        })
        .unwrap_or(Choice {
            version: &NO_VERSION,
            blocks: vec!["no_version"],
        })
}

pub(super) fn versions(package: &Value) -> impl Iterator<Item = &Value> {
    package["versions"]
        .as_object()
        .into_iter()
        .flat_map(|versions| versions.values())
}

pub(super) fn version_code(version: &Value) -> Option<i64> {
    version["manifest"]["versionCode"].as_i64()
}

pub(super) fn blocks(version: &Value, signers: Option<&[String]>) -> Vec<&'static str> {
    let manifest = &version["manifest"];
    let sdk = i64::from(BOOTSTRAP_ANDROID_SDK_INT);
    let mut blocks = Vec::new();
    if manifest["usesSdk"]["minSdkVersion"]
        .as_i64()
        .is_some_and(|min| min > sdk)
    {
        blocks.push("min_sdk");
    }
    if manifest["maxSdkVersion"]
        .as_i64()
        .is_some_and(|max| max < sdk)
    {
        blocks.push("max_sdk");
    }
    if manifest["signer"]["hasMultipleSigners"] == true {
        blocks.push("multiple_signers");
    }
    if signers.is_some_and(|signers| !is_signed_by(version, signers)) {
        blocks.push("other_signer");
    }
    blocks
}

pub(super) fn is_signed_by(version: &Value, signers: &[String]) -> bool {
    strings(&version["manifest"]["signer"]["sha256"])
        .iter()
        .any(|signer| signers.iter().any(|allowed| allowed == signer))
}

fn fits_abi(version: &Value) -> bool {
    let abis = strings(&version["manifest"]["nativecode"]);
    abis.is_empty() || abis.contains(&SUPPORTED_ABI)
}

pub(super) fn warnings(version: &Value) -> Vec<&'static str> {
    if strings(&version["manifest"]["nativecode"]).is_empty() {
        Vec::new()
    } else {
        vec!["native_code"]
    }
}

pub(super) fn anti_features(version: &Value) -> Vec<&str> {
    version["antiFeatures"]
        .as_object()
        .into_iter()
        .flat_map(|features| features.keys().map(String::as_str))
        .collect()
}

pub(super) fn permissions(version: &Value) -> Vec<&str> {
    ["usesPermission", "usesPermissionSdk23"]
        .iter()
        .filter_map(|field| version["manifest"][field].as_array())
        .flatten()
        .filter_map(|permission| permission["name"].as_str())
        .collect()
}

pub(super) fn google_signs(version: &Value) -> Vec<&str> {
    let anti_features = anti_features(version).into_iter();
    let permissions = permissions(version).into_iter();
    anti_features
        .filter(|feature| *feature == GOOGLE_ANTI_FEATURE)
        .chain(permissions.filter(|permission| {
            GOOGLE_PERMISSIONS
                .iter()
                .any(|prefix| permission.starts_with(prefix))
        }))
        .collect()
}

pub(super) fn google_services(version: &Value) -> &'static str {
    if google_signs(version).is_empty() {
        "none_found"
    } else {
        "possible"
    }
}

pub(super) fn strings(list: &Value) -> Vec<&str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}
