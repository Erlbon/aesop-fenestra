use serde_json::Value;

use crate::apk_signature::sha256_hex;
use crate::jar_signature::read_verified_entry;

use super::download::RemoteFile;
use super::Failure;

pub(super) const SIGNER_SHA256: &str =
    "43238d512c1e5eb2d6569f4a3afbf5523418b82e0a3ed1552770abb9a9c9ccab";
pub(super) const JAR_NAME: &str = "/entry.jar";
pub(super) const JAR_LIMIT: u64 = 64 * 1024;
const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug)]
pub(super) struct Entry {
    pub(super) timestamp: i64,
    pub(super) max_age_days: u16,
    pub(super) index: RemoteFile,
    pub(super) packages: u64,
    diffs: Vec<(String, RemoteFile)>,
}

impl Entry {
    pub(super) fn read(jar: &[u8], signer_sha256: &str) -> Result<Self, Failure> {
        let untrusted = |detail: String| {
            Failure::new(
                "index_signature",
                format!("the list of apps is not signed by F-Droid: {detail}"),
            )
        };
        let verified = read_verified_entry(jar, "entry.json")
            .map_err(untrusted)?
            .ok_or_else(|| untrusted("it has no signature".to_owned()))?;
        let [chain] = verified.chains.as_slice() else {
            return Err(untrusted(format!("{} signers", verified.chains.len())));
        };
        let [certificate] = chain.as_slice() else {
            return Err(untrusted(format!("{} certificates", chain.len())));
        };
        let signer = sha256_hex(certificate);
        if signer != signer_sha256 {
            return Err(untrusted(format!("the signer is {signer}")));
        }
        Self::parse(&verified.bytes)
            .ok_or_else(|| Failure::new("index_format", "F-Droid's entry.json cannot be read"))
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let entry: Value = serde_json::from_slice(bytes).ok()?;
        let diffs = entry["diffs"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(from, file)| Some((from.clone(), RemoteFile::from_json(file)?)))
            .collect::<Option<_>>()?;
        Some(Self {
            timestamp: entry["timestamp"].as_i64()?,
            max_age_days: u16::try_from(entry["maxAge"].as_u64()?).ok()?,
            index: RemoteFile::from_json(&entry["index"])?,
            packages: entry["index"]["numPackages"].as_u64()?,
            diffs,
        })
    }

    pub(super) fn is_newer_than(&self, stored: Option<i64>, now: i64) -> Result<bool, Failure> {
        if stored.is_some_and(|stored| self.timestamp < stored) {
            return Err(Failure::new(
                "index_rollback",
                "F-Droid gave an older list of apps than the one already here",
            ));
        }
        if is_stale(self.timestamp, self.max_age_days, now) {
            return Err(Failure::new(
                "index_stale",
                format!(
                    "F-Droid gave a list of apps that is more than {} days old, or this PC's clock is wrong",
                    self.max_age_days
                ),
            ));
        }
        Ok(stored != Some(self.timestamp))
    }

    pub(super) fn diff_from(&self, stored: i64) -> Option<&RemoteFile> {
        let stored = stored.to_string();
        self.diffs
            .iter()
            .find(|(from, _)| *from == stored)
            .map(|(_, file)| file)
    }
}

pub(super) fn is_stale(timestamp: i64, max_age_days: u16, now: i64) -> bool {
    now - timestamp > i64::from(max_age_days) * DAY_MILLIS
}
