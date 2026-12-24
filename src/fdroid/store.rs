use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use serde_json::{Map, Value};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use super::choose::{language, languages, localized_text, DEFAULT_LOCALE};
use super::entry::Entry;
use super::{Failure, Progress};

const SCHEMA: &str = "
    PRAGMA journal_mode = WAL;
    CREATE TABLE IF NOT EXISTS state (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        timestamp INTEGER NOT NULL,
        max_age_days INTEGER NOT NULL,
        repo TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS package (
        name TEXT PRIMARY KEY,
        updated INTEGER NOT NULL,
        json TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS text (
        package TEXT NOT NULL,
        language TEXT NOT NULL,
        name TEXT NOT NULL,
        folded TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS text_package ON text (package);
";

pub(super) struct State {
    pub(super) timestamp: i64,
    pub(super) max_age_days: u16,
    pub(super) repo: Value,
}

pub(super) struct Store {
    connection: Connection,
    path: PathBuf,
}

impl Store {
    pub(super) fn open(path: &Path) -> Result<Self, Failure> {
        let connection = Connection::open(path).map_err(|error| failure(path, error))?;
        connection
            .execute_batch(SCHEMA)
            .map_err(|error| failure(path, error))?;
        Ok(Self {
            connection,
            path: path.to_owned(),
        })
    }

    pub(super) fn read(path: &Path) -> Result<(Self, State), Failure> {
        let missing = || Failure::new("no_index", "the list of apps has not been downloaded yet");
        if !path.exists() {
            return Err(missing());
        }
        let store = Self::open(path)?;
        store
            .connection
            .execute_batch("BEGIN")
            .map_err(|error| failure(path, error))?;
        let state = store.state()?.ok_or_else(missing)?;
        Ok((store, state))
    }

    pub(super) fn package(&self, name: &str) -> Result<Option<Value>, Failure> {
        read_package(&self.connection, name).map_err(|error| failure(&self.path, error))
    }

    pub(super) fn find(&self, query: &str, locale: &str) -> Result<Vec<String>, Failure> {
        let query = fold(query);
        let words: Vec<&str> = query.split_whitespace().collect();
        let found = if words.is_empty() {
            recently_updated(&self.connection)
        } else {
            matching(&self.connection, &words, locale)
        };
        found.map_err(|error| failure(&self.path, error))
    }

    pub(super) fn state(&self) -> Result<Option<State>, Failure> {
        read_state(&self.connection).map_err(|error| failure(&self.path, error))
    }

    pub(super) fn package_count(&self) -> Result<u64, Failure> {
        count_packages(&self.connection).map_err(|error| failure(&self.path, error))
    }

    pub(super) fn replace(
        &mut self,
        entry: &Entry,
        repo: Value,
        packages: Map<String, Value>,
        progress: &mut Progress,
    ) -> Result<(), Failure> {
        let write = || {
            let transaction = self.connection.transaction()?;
            transaction.execute_batch("DELETE FROM package; DELETE FROM text;")?;
            let total = packages.len() as u64;
            for (done, (name, package)) in (0..).zip(packages) {
                progress.report("store", done, total);
                write_package(&transaction, &name, &package)?;
            }
            write_state(&transaction, entry, &repo)?;
            transaction.commit()
        };
        write().map_err(|error| failure(&self.path, error))
    }

    pub(super) fn merge(
        &mut self,
        entry: &Entry,
        repo_changes: Value,
        changes: Map<String, Value>,
        progress: &mut Progress,
    ) -> Result<bool, Failure> {
        let write = || {
            let transaction = self.connection.transaction()?;
            let total = changes.len() as u64;
            for (done, (name, change)) in (0..).zip(changes) {
                progress.report("store", done, total);
                let mut package = read_package(&transaction, &name)?.unwrap_or_default();
                delete_package(&transaction, &name)?;
                merge(&mut package, change);
                if !package.is_null() {
                    write_package(&transaction, &name, &package)?;
                }
            }
            if count_packages(&transaction)? != entry.packages {
                return Ok(false);
            }
            let mut repo = read_state(&transaction)?
                .map(|state| state.repo)
                .unwrap_or_default();
            merge(&mut repo, repo_changes);
            write_state(&transaction, entry, &repo)?;
            transaction.commit()?;
            Ok(true)
        };
        write().map_err(|error| failure(&self.path, error))
    }
}

fn failure(path: &Path, error: rusqlite::Error) -> Failure {
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => {
            Failure::new("busy", "the list of apps is in use, try again in a moment")
        }
        _ => Failure::disk(path, error),
    }
}

fn read_state(connection: &Connection) -> rusqlite::Result<Option<State>> {
    connection
        .query_row(
            "SELECT timestamp, max_age_days, repo FROM state",
            [],
            |row| {
                Ok(State {
                    timestamp: row.get(0)?,
                    max_age_days: row.get(1)?,
                    repo: json_column(row, 2)?,
                })
            },
        )
        .optional()
}

fn write_state(connection: &Connection, entry: &Entry, repo: &Value) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT OR REPLACE INTO state (id, timestamp, max_age_days, repo) VALUES (1, ?1, ?2, ?3)",
        params![entry.timestamp, entry.max_age_days, repo.to_string()],
    )?;
    Ok(())
}

fn count_packages(connection: &Connection) -> rusqlite::Result<u64> {
    connection.query_row("SELECT count(*) FROM package", [], |row| row.get(0))
}

fn read_package(connection: &Connection, name: &str) -> rusqlite::Result<Option<Value>> {
    connection
        .prepare_cached("SELECT json FROM package WHERE name = ?1")?
        .query_row([name], |row| json_column(row, 0))
        .optional()
}

fn recently_updated(connection: &Connection) -> rusqlite::Result<Vec<String>> {
    connection
        .prepare("SELECT name FROM package ORDER BY updated DESC, name")?
        .query_map([], |row| row.get(0))?
        .collect()
}

fn matching(
    connection: &Connection,
    words: &[&str],
    locale: &str,
) -> rusqlite::Result<Vec<String>> {
    let phrase = words.join(" ");
    let mut statement = connection.prepare(
        "SELECT text.package, text.name, text.folded, package.updated
         FROM text JOIN package ON package.name = text.package
         WHERE text.language IN (?1, ?2, 'en')",
    )?;
    let mut rows = statement.query(languages(locale))?;
    let mut places: HashMap<String, (u8, Reverse<i64>)> = HashMap::new();
    while let Some(row) = rows.next()? {
        let folded = row.get_ref(2)?.as_str()?;
        if !words.iter().all(|word| folded.contains(word)) {
            continue;
        }
        let rank = name_rank(row.get_ref(1)?.as_str()?, &phrase, words);
        let place = (rank, Reverse(row.get(3)?));
        let best = places.entry(row.get(0)?).or_insert(place);
        *best = (*best).min(place);
    }
    let mut found: Vec<_> = places
        .into_iter()
        .map(|(name, place)| (place, name))
        .collect();
    found.sort_unstable();
    Ok(found.into_iter().map(|(_, name)| name).collect())
}

fn name_rank(name: &str, phrase: &str, words: &[&str]) -> u8 {
    if name == phrase {
        0
    } else if name.starts_with(phrase) {
        1
    } else if words.iter().all(|word| name.contains(word)) {
        2
    } else {
        3
    }
}

fn delete_package(connection: &Connection, name: &str) -> rusqlite::Result<()> {
    connection
        .prepare_cached("DELETE FROM package WHERE name = ?1")?
        .execute([name])?;
    connection
        .prepare_cached("DELETE FROM text WHERE package = ?1")?
        .execute([name])?;
    Ok(())
}

fn write_package(connection: &Connection, name: &str, package: &Value) -> rusqlite::Result<()> {
    let metadata = &package["metadata"];
    connection
        .prepare_cached("INSERT INTO package (name, updated, json) VALUES (?1, ?2, ?3)")?
        .execute(params![
            name,
            metadata["lastUpdated"].as_i64().unwrap_or(0),
            package.to_string()
        ])?;

    let mut insert = connection.prepare_cached(
        "INSERT INTO text (package, language, name, folded) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for locale in locales(metadata) {
        let label = fold(localized_text(&metadata["name"], locale).unwrap_or(name));
        let summary = localized_text(&metadata["summary"], locale).unwrap_or_default();
        let folded = format!("{label}\n{}\n{}", fold(summary), fold(name));
        insert.execute(params![name, language(locale), label, folded])?;
    }
    Ok(())
}

fn locales(metadata: &Value) -> BTreeSet<&str> {
    let mut locales = BTreeSet::from([DEFAULT_LOCALE]);
    for field in ["name", "summary"] {
        locales.extend(
            metadata[field]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(locale, _)| locale.as_str()),
        );
    }
    locales
}

fn json_column(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<Value> {
    let text = row.get_ref(column)?.as_str()?;
    serde_json::from_str(text).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

fn fold(text: &str) -> String {
    text.nfkd()
        .filter(|character| !is_combining_mark(*character))
        .collect::<String>()
        .to_lowercase()
}

fn merge(target: &mut Value, change: Value) {
    let Value::Object(changes) = change else {
        *target = change;
        return;
    };
    if !target.is_object() {
        *target = Value::Object(Map::new());
    }
    for (key, change) in changes {
        if !change.is_null() {
            merge(&mut target[key], change);
        } else if let Some(fields) = target.as_object_mut() {
            fields.remove(&key);
        }
    }
}
