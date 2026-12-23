use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{RootCertStore, SignatureScheme};
use serde_json::{json, Value};

use crate::apk_signature::{
    expect_der, sha256_hex, signed_apk_bytes, DER_INTEGER, DER_SEQUENCE, DER_SET,
};
use crate::framework::android::util::base64::base64_encode;
use crate::framework::state::provider;
use crate::prefix::FenestraPrefix;

use super::choose::{choose, version_code};
use super::entry::{Entry, SIGNER_SHA256};
use super::refresh::refresh;
use super::view::View;
use super::{https, Failure, Folder};

const FDROID_ENTRY_JAR: &[u8] = include_bytes!("../dex_run/tests/fixtures/jar/entry.jar");
const TEST_CERTIFICATE: &[u8] =
    include_bytes!("../dex_run/tests/fixtures/tls/test_only_localhost_cert.der");
const TEST_KEY: &[u8] =
    include_bytes!("../dex_run/tests/fixtures/tls/test_only_localhost_key_pkcs8.der");
const BASE64_NO_WRAP: i32 = 2;
const DAY: i64 = 24 * 60 * 60 * 1000;
const FIRST: i64 = 1_797_000_000_000;
const SECOND: i64 = FIRST + DAY;

struct TestFolder {
    prefix: FenestraPrefix,
    folder: Folder,
}

impl TestFolder {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("aesopfenestra-fdroid-{}-{id}", std::process::id()));
        let prefix = FenestraPrefix::from_root(root);
        let folder = Folder::new(&prefix);
        Self { prefix, folder }
    }

    fn with_apps(apps: Value) -> Self {
        let folder = Self::new();
        let index = json!({
            "repo": { "antiFeatures": { "NonFreeNet": { "name": { "nb-NO": "Ufri tjeneste" } } } },
            "packages": apps,
        });
        Server::new(FIRST, &index, None)
            .refresh(&folder, FIRST)
            .unwrap();
        folder
    }

    fn install(&self, name: &str, version_code: i64, signer: &[u8]) {
        let app = self.prefix.app_dir(name).unwrap();
        let apk = app.join("source.apk");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(&apk, signed_apk_bytes(signer)).unwrap();
        let artifact = format!(
            "version=2\npackage={name}\napp_version_name_json=\"installed\"\napp_version_code_json=\"{version_code}\"\nlaunch_activity=Main\nsource_apk={}\nsource_size=1\nsource_modified_unix_millis=1\nentry_count=1\n",
            apk.display()
        );
        std::fs::write(app.join("package.artifact"), artifact).unwrap();
    }

    fn view<'a>(&self, locale: &'a str) -> View<'a> {
        View::open(&self.prefix, locale, FIRST).unwrap()
    }

    fn search(&self, locale: &str, words: &str) -> Vec<String> {
        let answer = self.view(locale).search(words, 50, 0).unwrap();
        package_names(&answer["apps"])
    }

    fn rows(&self, query: &str) -> Vec<String> {
        let connection = rusqlite::Connection::open(self.folder.database()).unwrap();
        let mut statement = connection.prepare(query).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }

    fn has_package(&self, name: &str) -> bool {
        self.rows("SELECT name FROM package")
            .contains(&name.to_owned())
    }

    fn staged_files(&self) -> usize {
        std::fs::read_dir(self.folder.staging())
            .expect("staging exists")
            .count()
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(self.prefix.root()).ok();
    }
}

fn package_names(apps: &Value) -> Vec<String> {
    let names = apps.as_array().unwrap().iter();
    names
        .map(|app| app["package"].as_str().unwrap().to_owned())
        .collect()
}

fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let content = parts.concat();
    let length = content.len() as u16;
    let mut encoded = vec![tag, 0x82];
    encoded.extend(length.to_be_bytes());
    encoded.extend(content);
    encoded
}

fn signature_block(signature_file: &[u8], signers: usize) -> Vec<u8> {
    let sha256 = der(
        DER_SEQUENCE,
        &[&[
            0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01,
        ]],
    );
    let signed_data_id = [
        0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02,
    ];
    let certificate = expect_der(TEST_CERTIFICATE, DER_SEQUENCE).unwrap();
    let body = expect_der(certificate.content, DER_SEQUENCE).unwrap();
    let version = expect_der(body.content, 0xa0).unwrap();
    let serial = expect_der(version.rest, DER_INTEGER).unwrap();
    let algorithm = expect_der(serial.rest, DER_SEQUENCE).unwrap();
    let issuer = expect_der(algorithm.rest, DER_SEQUENCE).unwrap();

    let key = PrivateKeyDer::try_from(TEST_KEY).unwrap();
    let signature = rustls::crypto::ring::sign::any_supported_type(&key)
        .unwrap()
        .choose_scheme(&[SignatureScheme::ECDSA_NISTP256_SHA256])
        .unwrap()
        .sign(signature_file)
        .unwrap();
    let signer = der(
        DER_SEQUENCE,
        &[
            &[DER_INTEGER, 1, 1],
            &der(DER_SEQUENCE, &[issuer.whole, serial.whole]),
            &sha256,
            &der(DER_SEQUENCE, &[]),
            &der(0x04, &[&signature]),
        ],
    );
    let signed_data = der(
        DER_SEQUENCE,
        &[
            &[DER_INTEGER, 1, 1],
            &der(DER_SET, &[&sha256]),
            &der(DER_SEQUENCE, &[]),
            &der(0xa0, &[TEST_CERTIFICATE]),
            &der(DER_SET, &vec![signer.as_slice(); signers]),
        ],
    );
    der(
        DER_SEQUENCE,
        &[&signed_data_id, &der(0xa0, &[&signed_data])],
    )
}

fn digest_line(name: &str, content: &[u8]) -> String {
    use sha2::Digest;
    let digest = base64_encode(&sha2::Sha256::digest(content), BASE64_NO_WRAP);
    format!("{name}: {}\r\n", String::from_utf8(digest).unwrap())
}

fn signed_jar(entry: &Value, signers: usize) -> Vec<u8> {
    let entry = entry.to_string();
    let manifest = format!(
        "Manifest-Version: 1.0\r\n\r\nName: entry.json\r\n{}\r\n",
        digest_line("SHA-256-Digest", entry.as_bytes())
    );
    let signature_file = format!(
        "Signature-Version: 1.0\r\n{}\r\n",
        digest_line("SHA-256-Digest-Manifest", manifest.as_bytes())
    );
    let block = signature_block(signature_file.as_bytes(), signers);

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, content) in [
        ("entry.json", entry.as_bytes()),
        ("META-INF/MANIFEST.MF", manifest.as_bytes()),
        ("META-INF/TEST.SF", signature_file.as_bytes()),
        ("META-INF/TEST.EC", &block),
    ] {
        zip.start_file(name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn test_signer() -> String {
    sha256_hex(TEST_CERTIFICATE)
}

fn file_json(name: &str, content: &[u8], packages: usize) -> Value {
    json!({
        "name": name,
        "sha256": sha256_hex(content),
        "size": content.len(),
        "numPackages": packages,
    })
}

struct Server {
    files: HashMap<String, Vec<u8>>,
    asked: RefCell<Vec<String>>,
}

impl Server {
    fn new(timestamp: i64, index: &Value, diff: Option<(i64, &Value)>) -> Self {
        let count = |index: &Value| index["packages"].as_object().unwrap().len();
        let content = index.to_string().into_bytes();
        let mut entry = json!({
            "timestamp": timestamp,
            "version": 30000,
            "maxAge": 14,
            "index": file_json("/index-v2.json", &content, count(index)),
            "diffs": {},
        });
        let mut files = HashMap::from([("/index-v2.json".to_owned(), content)]);
        if let Some((from, diff)) = diff {
            let content = diff.to_string().into_bytes();
            let name = format!("/diff/{from}.json");
            entry["diffs"][from.to_string()] = file_json(&name, &content, count(diff));
            files.insert(name, content);
        }
        files.insert("/entry.jar".to_owned(), signed_jar(&entry, 1));
        Self {
            files,
            asked: RefCell::default(),
        }
    }

    fn refresh(&self, folder: &TestFolder, now: i64) -> Result<Value, Failure> {
        let fetch = |name: &str| -> Result<Box<dyn Read>, Failure> {
            self.asked.borrow_mut().push(name.to_owned());
            match self.files.get(name) {
                Some(content) => Ok(Box::new(Cursor::new(content.clone()))),
                None => Err(Failure::new("gone", name)),
            }
        };
        refresh(&folder.folder, &fetch, &test_signer(), now)
    }
}

fn code<T>(result: Result<T, Failure>) -> &'static str {
    result.map(|_| ()).expect_err("must be refused").code
}

fn package(name: &str, updated: i64) -> Value {
    json!({
        "metadata": {
            "name": { "en-US": name },
            "summary": { "en-US": format!("The {name} app") },
            "lastUpdated": updated,
        },
        "versions": {},
    })
}

fn first_index() -> Value {
    json!({
        "repo": { "timestamp": FIRST, "antiFeatures": { "Ads": {} } },
        "packages": {
            "org.example.one": package("One", 1),
            "org.example.two": package("Two", 2),
            "org.example.three": package("Three", 3),
        },
    })
}

fn second_index() -> Value {
    let mut index = first_index();
    index["repo"] = json!({ "timestamp": SECOND, "antiFeatures": { "Tracking": {} } });
    index["packages"]["org.example.one"]["metadata"]["name"] = json!({ "nb-NO": "Én" });
    index["packages"]["org.example.one"]["metadata"]["categories"] = json!(["Games"]);
    index["packages"]
        .as_object_mut()
        .unwrap()
        .remove("org.example.two");
    index["packages"]["org.example.four"] = package("Four", 4);
    index
}

fn first_to_second_diff() -> Value {
    json!({
        "repo": { "timestamp": SECOND, "antiFeatures": { "Ads": null, "Tracking": {} } },
        "packages": {
            "org.example.one": { "metadata": {
                "name": { "en-US": null, "nb-NO": "Én" },
                "categories": ["Games"],
            } },
            "org.example.two": null,
            "org.example.four": package("Four", 4),
        },
    })
}

#[test]
fn recorded_fdroid_entry_jar_passes_the_pinned_signer() {
    let entry = Entry::read(FDROID_ENTRY_JAR, SIGNER_SHA256).expect("F-Droid signed this");

    assert_eq!(entry.timestamp, 1_797_442_303_038);
    assert_eq!(entry.packages, 5152);
    assert!(entry.diff_from(1_797_187_083_672).is_some());
    assert!(entry.diff_from(1).is_none());
}

#[test]
fn entry_with_another_or_a_second_signer_is_refused_as_in_fdroidclient_jar_index_verifier() {
    let entry = json!({
        "timestamp": FIRST,
        "maxAge": 14,
        "index": file_json("/index-v2.json", b"{}", 0),
    });

    assert!(Entry::read(&signed_jar(&entry, 1), &test_signer()).is_ok());
    assert_eq!(
        code(Entry::read(&signed_jar(&entry, 1), SIGNER_SHA256)),
        "index_signature"
    );
    for signers in [0, 2] {
        assert_eq!(
            code(Entry::read(&signed_jar(&entry, signers), &test_signer())),
            "index_signature"
        );
    }
}

#[test]
fn entry_naming_a_file_outside_the_repository_is_refused_decision_2653c() {
    for name in [
        "index-v2.json",
        "/../index-v2.json",
        "//evil.example/x",
        "/x HTTP/1.1\r\nX: y",
    ] {
        let entry = json!({
            "timestamp": FIRST,
            "maxAge": 14,
            "index": file_json(name, b"{}", 0),
        });
        assert_eq!(
            code(Entry::read(&signed_jar(&entry, 1), &test_signer())),
            "index_format",
            "{name}"
        );
    }
}

#[test]
fn unchanged_list_stops_after_the_entry_decision_4233a() {
    let folder = TestFolder::new();
    let server = Server::new(FIRST, &first_index(), None);

    assert_eq!(
        server.refresh(&folder, FIRST).unwrap(),
        json!({ "timestamp": FIRST, "packages": 3, "changed": true })
    );
    server.asked.borrow_mut().clear();
    assert_eq!(
        server.refresh(&folder, FIRST).unwrap(),
        json!({ "timestamp": FIRST, "packages": 3, "changed": false })
    );
    assert_eq!(*server.asked.borrow(), ["/entry.jar"]);
    assert_eq!(folder.staged_files(), 0);
}

#[test]
fn fdroidserver_dict_diff_gives_the_same_rows_as_the_full_index() {
    let by_diff = TestFolder::new();
    let by_index = TestFolder::new();
    let second = Server::new(
        SECOND,
        &second_index(),
        Some((FIRST, &first_to_second_diff())),
    );
    Server::new(FIRST, &first_index(), None)
        .refresh(&by_diff, FIRST)
        .unwrap();

    second.refresh(&by_diff, SECOND).unwrap();
    assert_eq!(
        *second.asked.borrow(),
        ["/entry.jar", format!("/diff/{FIRST}.json").as_str()]
    );
    second.refresh(&by_index, SECOND).unwrap();

    for query in [
        "SELECT timestamp || ' ' || max_age_days || ' ' || repo FROM state",
        "SELECT name || ' ' || updated || ' ' || json FROM package ORDER BY 1",
        "SELECT package || ' ' || language || ' ' || name || ' ' || folded FROM text ORDER BY 1",
    ] {
        assert_eq!(by_diff.rows(query), by_index.rows(query));
    }
}

#[test]
fn diff_that_leaves_the_wrong_package_count_gives_way_to_the_full_index_decision_2653c() {
    let folder = TestFolder::new();
    let mut diff = first_to_second_diff();
    diff["packages"]
        .as_object_mut()
        .unwrap()
        .remove("org.example.two");
    Server::new(FIRST, &first_index(), None)
        .refresh(&folder, FIRST)
        .unwrap();

    let second = Server::new(SECOND, &second_index(), Some((FIRST, &diff)));
    second.refresh(&folder, SECOND).unwrap();

    assert_eq!(second.asked.borrow().last().unwrap(), "/index-v2.json");
    assert!(!folder.has_package("org.example.two"));
}

#[test]
fn changed_index_byte_is_refused_and_the_old_list_stays_decision_2653c() {
    let folder = TestFolder::new();
    Server::new(FIRST, &first_index(), None)
        .refresh(&folder, FIRST)
        .unwrap();
    let mut second = Server::new(SECOND, &second_index(), None);
    second.files.get_mut("/index-v2.json").unwrap()[20] ^= 1;

    assert_eq!(code(second.refresh(&folder, SECOND)), "hash_mismatch");
    second
        .files
        .get_mut("/index-v2.json")
        .unwrap()
        .extend(b"    ");
    assert_eq!(code(second.refresh(&folder, SECOND)), "hash_mismatch");

    assert!(folder.has_package("org.example.two"));
    assert_eq!(folder.staged_files(), 0);
}

#[test]
fn older_list_and_list_past_its_max_age_are_refused_decision_2653c() {
    let folder = TestFolder::new();
    let first = Server::new(FIRST, &first_index(), None);
    let second = Server::new(SECOND, &second_index(), None);

    assert_eq!(
        code(second.refresh(&folder, SECOND + 14 * DAY + 1)),
        "index_stale"
    );
    second.refresh(&folder, SECOND + 14 * DAY).unwrap();
    assert_eq!(code(first.refresh(&folder, SECOND)), "index_rollback");
    assert_eq!(
        code(second.refresh(&folder, SECOND + 14 * DAY + 1)),
        "index_stale"
    );
    assert!(folder.has_package("org.example.four"));
}

#[test]
fn second_writer_is_told_that_the_first_is_busy_decision_2653c() {
    let folder = TestFolder::new();
    let server = Server::new(FIRST, &first_index(), None);

    let lock = folder.folder.lock().unwrap();
    assert_eq!(code(server.refresh(&folder, FIRST)), "busy");
    drop(lock);
    assert!(server.refresh(&folder, FIRST).is_ok());
}

fn version(code: i64, signer: &[u8], manifest: Value) -> Value {
    let mut version = json!({
        "file": { "name": format!("/{code}.apk"), "size": code * 1000, "sha256": sha256_hex(&code.to_le_bytes()) },
        "manifest": {
            "versionName": format!("v{code}"),
            "versionCode": code,
            "usesSdk": { "minSdkVersion": 21, "targetSdkVersion": 34 },
            "signer": { "sha256": [sha256_hex(signer)] },
        },
    });
    for (field, value) in manifest.as_object().unwrap() {
        version["manifest"][field] = value.clone();
    }
    version
}

fn with_versions(mut package: Value, versions: &[Value]) -> Value {
    for (key, version) in (0..).zip(versions) {
        package["versions"][i32::to_string(&key)] = version.clone();
    }
    package
}

fn offered(versions: &[Value], installed: Option<&[u8]>) -> (Option<i64>, Vec<&'static str>) {
    let package = with_versions(package("App", 1), versions);
    let installed = installed.map(|signer| vec![sha256_hex(signer)]);
    let choice = choose(&package, installed.as_deref());
    (version_code(choice.version), choice.blocks)
}

#[test]
fn version_offered_follows_fdroidclient_update_checker() {
    let plain = |code| version(code, b"dev", json!({}));
    let mut beta = plain(9);
    beta["releaseChannels"] = json!(["Beta"]);
    let two_signers = version(
        8,
        b"dev",
        json!({ "signer": { "sha256": [sha256_hex(b"dev")], "hasMultipleSigners": true } }),
    );
    let too_new = version(7, b"dev", json!({ "usesSdk": { "minSdkVersion": 36 } }));
    let too_old = version(6, b"dev", json!({ "maxSdkVersion": 34 }));
    let arm = version(5, b"dev", json!({ "nativecode": ["arm64-v8a"] }));
    let intel = version(
        4,
        b"dev",
        json!({ "nativecode": ["armeabi-v7a", "x86_64"] }),
    );

    let all = [
        plain(1),
        beta.clone(),
        two_signers,
        too_new.clone(),
        too_old,
        arm.clone(),
        intel,
    ];
    assert_eq!(offered(&all, None), (Some(4), vec![]));
    assert_eq!(offered(&[arm], None), (Some(5), vec![]));
    assert_eq!(offered(&[too_new], None), (Some(7), vec!["min_sdk"]));
    assert_eq!(offered(&[beta], None), (Some(9), vec!["beta"]));
    assert_eq!(offered(&[], None), (None, vec!["no_version"]));
}

#[test]
fn version_offered_keeps_the_signer_of_the_installed_app_as_fdroidclient_does() {
    let versions = [
        version(3, b"F-Droid", json!({})),
        version(2, b"dev", json!({})),
    ];

    assert_eq!(offered(&versions, None), (Some(3), vec![]));
    assert_eq!(offered(&versions, Some(b"dev")), (Some(2), vec![]));
    assert_eq!(
        offered(&versions, Some(b"someone")),
        (Some(3), vec!["other_signer"])
    );

    let mut preferring = with_versions(package("App", 1), &versions);
    preferring["metadata"]["preferredSigner"] = json!(sha256_hex(b"dev"));
    assert_eq!(version_code(choose(&preferring, None).version), Some(2));
}

#[test]
fn search_without_words_gives_the_most_recently_updated_first_decision_4232a() {
    let folder = TestFolder::with_apps(json!({
        "org.example.old": package("Old", 10),
        "org.example.new": package("New", 30),
        "org.example.middle": package("Middle", 20),
    }));

    let answer = folder.view("en-US").search("", 2, 1).unwrap();
    assert_eq!(answer["total"], 3);
    assert_eq!(
        package_names(&answer["apps"]),
        ["org.example.middle", "org.example.old"]
    );
}

#[test]
fn search_puts_name_hits_first_and_reads_the_users_language_or_english_decision_2653c() {
    let mut norwegian = package("Weather", 1);
    norwegian["metadata"]["name"]["nb-NO"] = json!("Været på Ås");
    norwegian["metadata"]["summary"]["de"] = json!("Das Wetter");
    let mut german = package("ignored", 1);
    german["metadata"]["name"] = json!({ "de": "Wetterfrosch" });
    let folder = TestFolder::with_apps(json!({
        "org.example.vaer": norwegian,
        "org.example.frosch": german,
        "org.example.summary": {
            "metadata": { "name": { "en-US": "Sky" }, "summary": { "en-US": "Shows the weather" }, "lastUpdated": 9 },
        },
        "org.example.pro": package("Weather pro", 1),
        "org.example.my": package("My weather", 1),
    }));

    assert_eq!(
        folder.search("en-US", "WEATHER"),
        [
            "org.example.vaer",
            "org.example.pro",
            "org.example.my",
            "org.example.summary"
        ]
    );
    assert_eq!(folder.search("nb-NO", "ås været"), ["org.example.vaer"]);
    assert_eq!(folder.search("nb-NO", "as"), ["org.example.vaer"]);
    assert_eq!(folder.search("en-US", "wetter"), ["org.example.frosch"]);
    assert_eq!(
        folder.search("de-DE", "wetter"),
        ["org.example.frosch", "org.example.vaer"]
    );
    assert_eq!(folder.search("en-US", "example.my"), ["org.example.my"]);
    assert_eq!(folder.search("en-US", "100% _"), [""; 0]);
}

fn app_with_everything() -> Value {
    let mut version = version(
        53,
        b"dev",
        json!({
            "nativecode": ["arm64-v8a"],
            "usesPermission": [
                { "name": "android.permission.INTERNET" },
                { "name": "com.google.android.c2dm.permission.RECEIVE" },
            ],
        }),
    );
    version["antiFeatures"] = json!({ "NonFreeNet": { "en-US": "Uses a closed server" } });
    version["whatsNew"] = json!({ "en-US": "Faster" });
    let mut app = package("Calc", 5);
    for (field, value) in [
        ("license", json!("GPL-3.0-only")),
        ("categories", json!(["Science & Education"])),
        (
            "description",
            json!({ "en-US": "A <b>calculator</b>", "nb-NO": "En kalkulator" }),
        ),
        ("authorName", json!("Ada")),
        ("webSite", json!("https://example.org")),
        ("sourceCode", json!("file:///C:/Windows/System32/calc.exe")),
        (
            "screenshots",
            json!({ "phone": { "en-US": [
                { "name": "/org.example.calc/1.png", "sha256": sha256_hex(b"1") },
                { "name": "/org.example.calc/2.png", "sha256": "../../evil" },
            ] } }),
        ),
    ] {
        app["metadata"][field] = value;
    }
    with_versions(app, &[version])
}

#[test]
fn search_shows_apps_with_native_code_and_anti_features_decisions_4234a_4235a() {
    let folder = TestFolder::with_apps(json!({ "org.example.calc": app_with_everything() }));
    folder.install("org.example.calc", 52, b"dev");

    assert_eq!(
        folder.view("en-US").search("calc", 50, 0).unwrap(),
        json!({
            "index": { "timestamp": FIRST, "stale": false },
            "total": 1,
            "apps": [{
                "package": "org.example.calc",
                "label": "Calc",
                "summary": "The Calc app",
                "icon": null,
                "version_name": "v53",
                "version_code": 53,
                "download_size": 53_000,
                "updated": 5,
                "license": "GPL-3.0-only",
                "categories": ["Science & Education"],
                "anti_features": ["NonFreeNet"],
                "blocks": [],
                "warnings": ["native_code"],
                "google_services": "possible",
                "installed_version_code": 52,
                "update": true,
            }],
        })
    );
}

#[test]
fn info_adds_what_the_app_page_needs_and_only_web_links_and_hashes_decision_2653c() {
    let mut app = app_with_everything();
    app["versions"]["1"] = version(60, b"F-Droid", json!({}));
    app["versions"]["1"]["releaseChannels"] = json!(["Beta"]);
    let folder = TestFolder::with_apps(json!({ "org.example.calc": app }));
    folder.install("org.example.calc", 53, b"dev");
    let view = folder.view("nb-NO");

    let info = view.info("org.example.calc").unwrap();
    let mut expected = view.search("calc", 1, 0).unwrap()["apps"][0].take();
    assert_eq!(expected["update"], false);
    for (field, value) in [
        ("description", json!("En kalkulator")),
        ("whats_new", json!("Faster")),
        ("author", json!("Ada")),
        ("web_site", json!("https://example.org")),
        ("source_code", json!(null)),
        ("issue_tracker", json!(null)),
        (
            "anti_features",
            json!([{ "id": "NonFreeNet", "name": "Ufri tjeneste", "reason": "Uses a closed server" }]),
        ),
        (
            "permissions",
            json!([
                "android.permission.INTERNET",
                "com.google.android.c2dm.permission.RECEIVE"
            ]),
        ),
        (
            "google_signs",
            json!(["com.google.android.c2dm.permission.RECEIVE"]),
        ),
        (
            "screenshots",
            json!([{ "id": sha256_hex(b"1"), "path": null }]),
        ),
        (
            "versions",
            json!([
                {
                    "version_name": "v60", "version_code": 60, "download_size": 60_000,
                    "min_sdk": 21, "target_sdk": 34, "abis": [],
                    "signer_sha256": [sha256_hex(b"F-Droid")], "channels": ["Beta"],
                    "blocks": ["other_signer"], "warnings": [],
                },
                {
                    "version_name": "v53", "version_code": 53, "download_size": 53_000,
                    "min_sdk": 21, "target_sdk": 34, "abis": ["arm64-v8a"],
                    "signer_sha256": [sha256_hex(b"dev")], "channels": [],
                    "blocks": [], "warnings": ["native_code"],
                },
            ]),
        ),
    ] {
        expected[field] = value;
    }
    assert_eq!(info, expected);
    assert_eq!(code(view.info("org.example.missing")), "not_found");
}

#[test]
fn updates_are_newer_versions_by_the_installed_apps_signer_decision_2653c() {
    let mut vulnerable = version(1, b"dev", json!({}));
    vulnerable["antiFeatures"] = json!({ "KnownVuln": {} });
    let mut newer = version(2, b"dev", json!({}));
    newer["whatsNew"] = json!({ "en-US": "Safe again" });
    let app = with_versions(package("App", 1), &[vulnerable, newer]);
    let folder = TestFolder::with_apps(json!({
        "org.example.behind": app,
        "org.example.current": app,
        "org.example.other": app,
        "org.example.absent": app,
    }));
    folder.install("org.example.behind", 1, b"dev");
    folder.install("org.example.current", 2, b"dev");
    folder.install("org.example.other", 1, b"someone else");
    folder.install("org.example.sideloaded", 1, b"dev");

    assert_eq!(
        folder.view("en-US").updates().unwrap(),
        json!({
            "index": { "timestamp": FIRST, "stale": false },
            "updates": [{
                "package": "org.example.behind",
                "label": "App",
                "installed_version_name": "installed",
                "installed_version_code": 1,
                "version_name": "v2",
                "version_code": 2,
                "download_size": 2000,
                "whats_new": "Safe again",
                "known_vulnerability": true,
            }],
        })
    );
}

#[test]
fn reading_works_during_a_refresh_and_says_so_when_there_is_no_list_decision_2653c() {
    let folder = TestFolder::new();
    let open = |now| View::open(&folder.prefix, "en-US", now);
    assert_eq!(code(open(FIRST)), "no_index");
    Server::new(FIRST, &first_index(), None)
        .refresh(&folder, FIRST)
        .unwrap();

    let writer = rusqlite::Connection::open(folder.folder.database()).unwrap();
    writer
        .execute_batch("BEGIN IMMEDIATE; DELETE FROM package; DELETE FROM text;")
        .unwrap();
    assert_eq!(folder.search("en-US", "two"), ["org.example.two"]);

    let late = open(FIRST + 14 * DAY + 1).unwrap();
    assert_eq!(late.search("", 1, 0).unwrap()["index"]["stale"], true);
}

fn response(head: &str, body: &[u8]) -> Result<Vec<u8>, &'static str> {
    let bytes = [head.as_bytes(), b"\r\n\r\n", body].concat();
    let mut content = Vec::new();
    https::read_response(Cursor::new(bytes))
        .map_err(|failure| failure.code)?
        .read_to_end(&mut content)
        .map_err(|error| https::read_failure(error).code)?;
    Ok(content)
}

fn gzip(content: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(content).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn http_body_is_read_as_rfc_9112_frames_it() {
    let ok = "HTTP/1.1 200 OK";

    assert_eq!(
        response(&format!("{ok}\r\ncontent-length: 5"), b"hello and more"),
        Ok(b"hello".to_vec())
    );
    assert_eq!(
        response(
            &format!("{ok}\r\nTransfer-Encoding: chunked"),
            b"5\r\nhello\r\n1;x=y\r\n!\r\n0\r\n\r\n"
        ),
        Ok(b"hello!".to_vec())
    );
    let packed = gzip(b"hello");
    assert_eq!(
        response(
            &format!(
                "{ok}\r\nContent-Encoding: gzip\r\nContent-Length: {}",
                packed.len()
            ),
            &packed
        ),
        Ok(b"hello".to_vec())
    );
}

#[test]
fn http_answer_that_is_cut_short_or_not_a_file_is_refused() {
    let ok = "HTTP/1.1 200 OK";
    let packed = gzip(b"hello");

    for (head, body) in [
        (format!("{ok}\r\nContent-Length: 5"), &b"hell"[..]),
        (format!("{ok}\r\nTransfer-Encoding: chunked"), b"5\r\nhel"),
        (
            format!("{ok}\r\nTransfer-Encoding: chunked"),
            b"5\r\nhello\r\n",
        ),
        (
            format!("{ok}\r\nContent-Encoding: gzip"),
            &packed[..packed.len() - 9],
        ),
    ] {
        assert_eq!(response(&head, body), Err("truncated"), "{head}");
    }
    assert_eq!(response("HTTP/1.1 404 Not Found", b""), Err("gone"));
    assert_eq!(response("HTTP/1.1 302 Found", b""), Err("server"));
    assert_eq!(response("hello", b""), Err("server"));
    assert_eq!(
        response(&format!("{ok}\r\nTransfer-Encoding: chunked"), b"zz\r\n"),
        Err("server")
    );
}

#[test]
fn entry_jar_over_64_kib_is_refused_decision_2653c() {
    let folder = TestFolder::new();
    let mut server = Server::new(FIRST, &first_index(), None);
    server
        .files
        .insert("/entry.jar".to_owned(), vec![0; 64 * 1024 + 1]);

    assert_eq!(code(server.refresh(&folder, FIRST)), "index_format");
}

fn get_from_local_tls_server(host: &'static str) -> Result<Vec<u8>, &'static str> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let key = PrivateKeyDer::try_from(TEST_KEY).unwrap().clone_key();
    let config = rustls::ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(TEST_CERTIFICATE)], key)
        .unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let connection = rustls::ServerConnection::new(Arc::new(config)).unwrap();
        let mut stream = rustls::StreamOwned::new(connection, stream);
        let mut request = [0; 1024];
        let count = stream.read(&mut request).unwrap_or(0);
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
        String::from_utf8_lossy(&request[..count]).into_owned()
    });
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(TEST_CERTIFICATE)).unwrap();

    let mut content = Vec::new();
    let result = https::exchange(
        TcpStream::connect(address).unwrap(),
        host,
        roots,
        "/entry.jar",
    )
    .and_then(|mut body| body.read_to_end(&mut content).map_err(https::read_failure))
    .map_err(|failure| failure.code);
    let request = server.join().unwrap();
    assert_eq!(
        request.starts_with("GET /repo/entry.jar HTTP/1.1\r\n"),
        result.is_ok()
    );
    result.map(|_| content)
}

#[test]
fn https_client_accepts_a_trusted_certificate_only_for_its_own_host_name() {
    assert_eq!(get_from_local_tls_server("localhost"), Ok(b"ok".to_vec()));
    assert_eq!(get_from_local_tls_server("f-droid.org"), Err("server"));
}
