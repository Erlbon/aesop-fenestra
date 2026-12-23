use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{RootCertStore, SignatureScheme};
use serde_json::{json, Value};

use crate::apk_signature::{expect_der, sha256_hex, DER_INTEGER, DER_SEQUENCE, DER_SET};
use crate::framework::android::util::base64::base64_encode;
use crate::framework::state::provider;

use super::entry::{Entry, SIGNER_SHA256};
use super::refresh::refresh;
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

struct TestFolder(Folder);

impl TestFolder {
    fn new() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let root: PathBuf =
            std::env::temp_dir().join(format!("aesopfenestra-fdroid-{}-{id}", std::process::id()));
        Self(Folder { root })
    }

    fn rows(&self, query: &str) -> Vec<String> {
        let connection = rusqlite::Connection::open(self.0.database()).unwrap();
        let mut statement = connection.prepare(query).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }

    fn has_package(&self, name: &str) -> bool {
        self.rows("SELECT name FROM package")
            .contains(&name.to_owned())
    }

    fn staged_files(&self) -> usize {
        std::fs::read_dir(self.0.staging())
            .expect("staging exists")
            .count()
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0.root).ok();
    }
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
        refresh(&folder.0, &fetch, &test_signer(), now)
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

    let lock = folder.0.lock().unwrap();
    assert_eq!(code(server.refresh(&folder, FIRST)), "busy");
    drop(lock);
    assert!(server.refresh(&folder, FIRST).is_ok());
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
