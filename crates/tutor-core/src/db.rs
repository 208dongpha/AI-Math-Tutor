//! SQLite storage: connections, schema migrations and health checks.
//!
//! M1 owns storage and transactions only. Later modules add attempt/mastery
//! workflows on top of the schema created here.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::Connection;
use serde::Serialize;

use crate::error::DbError;

/// Current schema version stored in `PRAGMA user_version`.
pub const SCHEMA_VERSION: u32 = 3;

/// Bounded default wait for a locked database.
pub const DEFAULT_BUSY_TIMEOUT: Duration = Duration::from_millis(5000);

// Primary SQLite result codes we translate into typed errors.
const SQLITE_BUSY: i32 = 5;
const SQLITE_LOCKED: i32 = 6;
const SQLITE_CORRUPT: i32 = 11;
const SQLITE_NOT_A_DATABASE: i32 = 26;

/// Initial schema. Runs in one transaction together with the version bump.
const SCHEMA_V1: &str = r#"
CREATE TABLE attempts (
    id INTEGER PRIMARY KEY,
    concept_id TEXT NOT NULL,
    exercise TEXT NOT NULL,
    answer TEXT NOT NULL,
    verdict TEXT NOT NULL,
    evidence TEXT,
    hint_level INTEGER NOT NULL DEFAULT 0 CHECK (hint_level >= 0),
    error_ids TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE mastery (
    concept_id TEXT PRIMARY KEY,
    probability REAL NOT NULL CHECK (probability >= 0.0 AND probability <= 1.0),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE mastery_events (
    id INTEGER PRIMARY KEY,
    attempt_id INTEGER NOT NULL REFERENCES attempts(id),
    concept_id TEXT NOT NULL,
    prior REAL NOT NULL CHECK (prior >= 0.0 AND prior <= 1.0),
    posterior REAL NOT NULL CHECK (posterior >= 0.0 AND posterior <= 1.0),
    param_version TEXT NOT NULL
);

CREATE TABLE sessions (
    id INTEGER PRIMARY KEY,
    state TEXT NOT NULL,
    concept_id TEXT,
    wrong_count INTEGER NOT NULL DEFAULT 0 CHECK (wrong_count >= 0),
    probe_count INTEGER NOT NULL DEFAULT 0 CHECK (probe_count >= 0),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE documents (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    hash TEXT NOT NULL UNIQUE
);

CREATE TABLE chunks (
    id INTEGER PRIMARY KEY,
    document_id INTEGER NOT NULL REFERENCES documents(id),
    page INTEGER,
    heading TEXT,
    text TEXT NOT NULL,
    embedding BLOB
);
"#;

/// Additive v1 -> v2 migration for the M5 tutor session state machine.
///
/// `sessions.state` carries the persisted phase. The new columns hold the
/// current item, shown hint level, item rotation marker, diagnosis payloads,
/// optimistic revision and loaded content version. Legacy rows keep defaults.
const MIGRATION_V1_TO_V2: &str = r#"
ALTER TABLE sessions ADD COLUMN item_id TEXT;
ALTER TABLE sessions ADD COLUMN hint_level INTEGER NOT NULL DEFAULT 0 CHECK (hint_level >= 0);
ALTER TABLE sessions ADD COLUMN item_rotation TEXT;
ALTER TABLE sessions ADD COLUMN hypotheses TEXT NOT NULL DEFAULT '[]';
ALTER TABLE sessions ADD COLUMN probe_records TEXT NOT NULL DEFAULT '[]';
ALTER TABLE sessions ADD COLUMN active_probe TEXT;
ALTER TABLE sessions ADD COLUMN revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0);
ALTER TABLE sessions ADD COLUMN content_version INTEGER NOT NULL DEFAULT 0 CHECK (content_version >= 0);
"#;

/// Additive v2 -> v3 migration for committed Reteach terminal decisions.
///
/// The nullable JSON column stores `{conceptId, uncertainty}` once a Gap or
/// Inconclusive decision is committed, independent of later mastery changes.
const MIGRATION_V2_TO_V3: &str = r#"
ALTER TABLE sessions ADD COLUMN reteach_decision TEXT;
"#;

/// Connection options.
#[derive(Debug, Clone, Copy)]
pub struct DatabaseOptions {
    /// How long a query waits for a competing writer before returning `DB_BUSY`.
    pub busy_timeout: Duration,
}

impl Default for DatabaseOptions {
    fn default() -> Self {
        Self {
            busy_timeout: DEFAULT_BUSY_TIMEOUT,
        }
    }
}

/// Readiness information shown by the desktop diagnostics view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseHealth {
    /// Version stored in `PRAGMA user_version`.
    pub schema_version: u32,
    /// Effective journal mode, normally `wal`.
    pub journal_mode: String,
    /// Whether a real FTS5 table and match query worked.
    pub fts5: bool,
}

/// A local SQLite database with one shared connection.
///
/// Operations stay short; never hold this lock across an LLM await.
#[derive(Debug)]
pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    /// Opens or creates the database with default options.
    pub fn open(path: &Path) -> Result<Self, DbError> {
        Self::open_with_options(path, DatabaseOptions::default())
    }

    /// Opens or creates the database with explicit options.
    pub fn open_with_options(path: &Path, options: DatabaseOptions) -> Result<Self, DbError> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).map_err(|_| DbError::OpenFailed)?;
        }

        let mut connection = Connection::open(path).map_err(map_rusqlite_error)?;
        configure_connection(&connection, options.busy_timeout)?;

        // Reject a newer schema before changing the journal mode. Enabling WAL
        // writes to the file header, so doing it first would modify a database
        // this version must leave untouched.
        let version = read_schema_version(&connection)?;
        if version > i64::from(SCHEMA_VERSION) {
            return Err(DbError::SchemaUnsupported {
                found: u32::try_from(version).unwrap_or(u32::MAX),
                supported: SCHEMA_VERSION,
            });
        }
        if version < 0 {
            return Err(DbError::OpenFailed);
        }

        enable_wal(&connection)?;
        if version < i64::from(SCHEMA_VERSION) {
            migrate(&mut connection, version)?;
        }

        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// Reads schema version, journal mode and FTS5 availability.
    pub fn health(&self) -> Result<DatabaseHealth, DbError> {
        let connection = self.lock()?;
        let schema_version =
            u32::try_from(read_schema_version(&connection)?).map_err(|_| DbError::OpenFailed)?;
        let journal_mode: String = connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .map_err(map_rusqlite_error)?;
        let fts5 = fts5_available(&connection)?;

        Ok(DatabaseHealth {
            schema_version,
            journal_mode,
            fts5,
        })
    }

    /// Runs a short operation on the shared connection.
    ///
    /// Later modules use this for transactional attempt/mastery writes.
    pub fn with_connection<T>(
        &self,
        operation: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, DbError> {
        let mut connection = self.lock()?;
        operation(&mut connection).map_err(map_rusqlite_error)
    }

    /// Runs a short operation on the shared connection while preserving a
    /// caller-defined error type that can represent database and domain failures.
    pub(crate) fn with_connection_error<T, E>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T, E>,
    ) -> Result<T, E>
    where
        E: From<DbError>,
    {
        let mut connection = self.lock()?;
        operation(&mut connection)
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, DbError> {
        self.connection.lock().map_err(|_| DbError::OpenFailed)
    }
}

fn configure_connection(connection: &Connection, busy_timeout: Duration) -> Result<(), DbError> {
    connection
        .busy_timeout(busy_timeout)
        .map_err(map_rusqlite_error)?;

    connection
        .pragma_update(None, "foreign_keys", true)
        .map_err(map_rusqlite_error)?;
    let foreign_keys: i64 = connection
        .pragma_query_value(None, "foreign_keys", |row| row.get(0))
        .map_err(map_rusqlite_error)?;
    if foreign_keys != 1 {
        return Err(DbError::OpenFailed);
    }

    Ok(())
}

fn enable_wal(connection: &Connection) -> Result<(), DbError> {
    let journal_mode: String = connection
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .map_err(map_rusqlite_error)?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(DbError::OpenFailed);
    }

    Ok(())
}

fn read_schema_version(connection: &Connection) -> Result<i64, DbError> {
    connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(map_rusqlite_error)
}

fn migrate(connection: &mut Connection, from_version: i64) -> Result<(), DbError> {
    let transaction = connection.transaction().map_err(map_rusqlite_error)?;
    if from_version == 0 {
        transaction
            .execute_batch(SCHEMA_V1)
            .map_err(map_rusqlite_error)?;
    }
    if from_version <= 1 {
        transaction
            .execute_batch(MIGRATION_V1_TO_V2)
            .map_err(map_rusqlite_error)?;
    }
    if from_version <= 2 {
        transaction
            .execute_batch(MIGRATION_V2_TO_V3)
            .map_err(map_rusqlite_error)?;
    }
    transaction
        .pragma_update(None, "user_version", i64::from(SCHEMA_VERSION))
        .map_err(map_rusqlite_error)?;
    transaction.commit().map_err(map_rusqlite_error)
}

fn fts5_available(connection: &Connection) -> Result<bool, DbError> {
    connection
        .execute_batch("DROP TABLE IF EXISTS temp.fts5_probe;")
        .map_err(map_rusqlite_error)?;

    if let Err(error) =
        connection.execute_batch("CREATE VIRTUAL TABLE temp.fts5_probe USING fts5(body);")
    {
        if is_missing_fts5(&error) {
            return Ok(false);
        }
        return Err(map_rusqlite_error(error));
    }

    connection
        .execute("INSERT INTO temp.fts5_probe(body) VALUES (?1)", ["probe"])
        .map_err(map_rusqlite_error)?;
    let matches: i64 = connection
        .query_row(
            "SELECT count(*) FROM temp.fts5_probe WHERE body MATCH 'probe'",
            [],
            |row| row.get(0),
        )
        .map_err(map_rusqlite_error)?;
    connection
        .execute_batch("DROP TABLE temp.fts5_probe;")
        .map_err(map_rusqlite_error)?;

    Ok(matches == 1)
}

fn is_missing_fts5(error: &rusqlite::Error) -> bool {
    error.to_string().contains("no such module: fts5")
}

pub(crate) fn map_rusqlite_error(error: rusqlite::Error) -> DbError {
    if let rusqlite::Error::SqliteFailure(inner, _) = &error {
        let primary = inner.extended_code & 0xff;
        if primary == SQLITE_CORRUPT || primary == SQLITE_NOT_A_DATABASE {
            return DbError::Corrupt;
        }
        if primary == SQLITE_BUSY || primary == SQLITE_LOCKED {
            return DbError::Busy;
        }
    }
    DbError::OpenFailed
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn temporary_database() -> (TempDir, PathBuf) {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("tutor.sqlite3");
        (directory, path)
    }

    fn insert_document(database: &Database, hash: &str) {
        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO documents (name, hash) VALUES (?1, ?2)",
                    ["document", hash],
                )?;
                Ok(())
            })
            .expect("insert document");
    }

    fn column_names(database: &Database, table: &str) -> Vec<String> {
        database
            .with_connection(|connection| {
                let sql = format!("SELECT name FROM pragma_table_info('{table}') ORDER BY cid");
                let mut statement = connection.prepare(&sql)?;
                let rows = statement.query_map([], |row| row.get(0))?;
                rows.collect()
            })
            .expect("column names")
    }

    #[test]
    fn open_creates_schema_and_health_reports_wal_fk_fts5() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");
        let health = database.health().expect("health");

        assert_eq!(health.schema_version, SCHEMA_VERSION);
        assert!(health.journal_mode.eq_ignore_ascii_case("wal"));
        assert!(health.fts5, "bundled SQLite must provide FTS5");
    }

    #[test]
    fn reopen_preserves_rows_and_schema_version() {
        let (_directory, path) = temporary_database();
        {
            let database = Database::open(&path).expect("open database");
            insert_document(&database, "hash-1");
        }

        let database = Database::open(&path).expect("reopen database");
        let count: i64 = database
            .with_connection(|connection| {
                connection.query_row("SELECT count(*) FROM documents", [], |row| row.get(0))
            })
            .expect("count documents");
        assert_eq!(count, 1);

        let health = database.health().expect("health");
        assert_eq!(health.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn migrates_v1_schema_additively_and_preserves_history() {
        let (_directory, path) = temporary_database();
        {
            let raw = Connection::open(&path).expect("raw v1 connection");
            raw.execute_batch(SCHEMA_V1).expect("create v1 schema");
            raw.pragma_update(None, "user_version", 1)
                .expect("set v1 user_version");
            raw.execute_batch(
                r#"
                INSERT INTO attempts
                    (id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at)
                VALUES
                    (7, 'power-rule', '{"id":"direct-square"}', '{"answer":"2x"}',
                     'Verified', '{"status":"verified"}', 0, NULL, '2026-12-20T00:00:00.000Z');
                INSERT INTO mastery (concept_id, probability, updated_at)
                VALUES ('power-rule', 0.7, '2026-12-20T00:00:00.000Z');
                INSERT INTO mastery_events
                    (id, attempt_id, concept_id, prior, posterior, param_version)
                VALUES (3, 7, 'power-rule', 0.3, 0.7, 'bkt-v1');
                INSERT INTO sessions
                    (id, state, concept_id, wrong_count, probe_count, updated_at)
                VALUES (4, 'present', 'power-rule', 2, 1, '2026-12-20T00:00:00.000Z');
                INSERT INTO documents (id, name, hash)
                VALUES (5, 'notes.md', 'hash-v1');
                INSERT INTO chunks (id, document_id, page, heading, text, embedding)
                VALUES (6, 5, 2, 'Limits', 'saved text', NULL);
                "#,
            )
            .expect("seed v1 history");
        }

        let database = Database::open(&path).expect("migrate v1 database");
        let health = database.health().expect("migrated health");
        assert_eq!(SCHEMA_VERSION, 3);
        assert_eq!(health.schema_version, 3);
        let columns = column_names(&database, "sessions");
        assert!(
            columns.contains(&"revision".to_string()),
            "migration must add tutor session columns"
        );
        assert!(
            columns.contains(&"reteach_decision".to_string()),
            "migration must add persisted Reteach decision"
        );

        let session = database
            .with_connection(|connection| {
                connection.query_row(
                    "SELECT state, concept_id, wrong_count, probe_count, updated_at, \
                            item_id, hint_level, item_rotation, hypotheses, probe_records, \
                            active_probe, revision, content_version, reteach_decision \
                     FROM sessions WHERE id = 4",
                    [],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, Option<String>>(5)?,
                            row.get::<_, i64>(6)?,
                            row.get::<_, Option<String>>(7)?,
                            row.get::<_, String>(8)?,
                            row.get::<_, String>(9)?,
                            row.get::<_, Option<String>>(10)?,
                            row.get::<_, i64>(11)?,
                            row.get::<_, i64>(12)?,
                            row.get::<_, Option<String>>(13)?,
                        ))
                    },
                )
            })
            .expect("migrated legacy session row");
        assert_eq!(session.0, "present");
        assert_eq!(session.1.as_deref(), Some("power-rule"));
        assert_eq!((session.2, session.3), (2, 1));
        assert_eq!(session.4, "2026-12-20T00:00:00.000Z");
        assert_eq!(session.5, None);
        assert_eq!(session.6, 0);
        assert_eq!(session.7, None);
        assert_eq!(session.8, "[]");
        assert_eq!(session.9, "[]");
        assert_eq!(session.10, None);
        assert_eq!(session.11, 0);
        assert_eq!(session.12, 0);
        assert_eq!(session.13, None);

        let history = database
            .with_connection(|connection| {
                connection.query_row(
                    "SELECT \
                        (SELECT count(*) FROM attempts), \
                        (SELECT count(*) FROM mastery), \
                        (SELECT count(*) FROM mastery_events), \
                        (SELECT count(*) FROM documents), \
                        (SELECT count(*) FROM chunks)",
                    [],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, i64>(4)?,
                        ))
                    },
                )
            })
            .expect("preserved v1 history counts");
        assert_eq!(history, (1, 1, 1, 1, 1));

        let (attempt_exercise, probability, posterior, chunk_text) = database
            .with_connection(|connection| {
                let attempt_exercise: String = connection.query_row(
                    "SELECT exercise FROM attempts WHERE id = 7",
                    [],
                    |row| row.get(0),
                )?;
                let probability: f64 = connection.query_row(
                    "SELECT probability FROM mastery WHERE concept_id = 'power-rule'",
                    [],
                    |row| row.get(0),
                )?;
                let posterior: f64 = connection.query_row(
                    "SELECT posterior FROM mastery_events WHERE id = 3",
                    [],
                    |row| row.get(0),
                )?;
                let chunk_text: String =
                    connection
                        .query_row("SELECT text FROM chunks WHERE id = 6", [], |row| row.get(0))?;
                Ok((attempt_exercise, probability, posterior, chunk_text))
            })
            .expect("preserved v1 history values");
        assert_eq!(attempt_exercise, r#"{"id":"direct-square"}"#);
        assert_eq!(probability, 0.7);
        assert_eq!(posterior, 0.7);
        assert_eq!(chunk_text, "saved text");
    }

    #[test]
    fn migrates_v2_schema_additively_and_preserves_tutor_session_rows() {
        let (_directory, path) = temporary_database();
        {
            let raw = Connection::open(&path).expect("raw v2 connection");
            raw.execute_batch(SCHEMA_V1).expect("create v1 schema");
            raw.execute_batch(MIGRATION_V1_TO_V2)
                .expect("apply v2 schema");
            raw.pragma_update(None, "user_version", 2)
                .expect("set v2 user_version");
            raw.execute_batch(
                r#"
                INSERT INTO attempts
                    (id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at)
                VALUES
                    (1, 'product-rule', '{"id":"product-x-sin-x"}', '{"result":"cos(x)"}',
                     'Incorrect', '{"status":"incorrect"}', 2, '["E2"]', '2026-12-26T00:00:00.000Z');
                INSERT INTO mastery (concept_id, probability, updated_at)
                VALUES ('product-rule', 0.12, '2026-12-26T00:00:00.000Z');
                INSERT INTO mastery_events
                    (id, attempt_id, concept_id, prior, posterior, param_version)
                VALUES (1, 1, 'product-rule', 0.3, 0.12, 'bkt-v1');
                INSERT INTO sessions
                    (id, state, concept_id, wrong_count, probe_count, updated_at, item_id,
                     hint_level, item_rotation, hypotheses, probe_records, active_probe,
                     revision, content_version)
                VALUES
                    (9, 'reteach', 'product-rule', 0, 2, '2026-12-26T00:00:00.000Z', NULL,
                     0, 'product-x-sin-x', '[{"errorId":"E2","conceptId":"product-rule"}]',
                     '[{"conceptId":"product-rule","outcome":"incorrect"},{"conceptId":"product-rule","outcome":"incorrect"}]',
                     NULL, 6, 1);
                "#,
            )
            .expect("seed v2 tutor session history");
        }

        let database = Database::open(&path).expect("migrate v2 database");
        let health = database.health().expect("migrated health");
        assert_eq!(health.schema_version, SCHEMA_VERSION);
        assert_eq!(SCHEMA_VERSION, 3);
        assert!(
            column_names(&database, "sessions").contains(&"reteach_decision".to_string()),
            "migration must add persisted Reteach decision"
        );
        let row = database
            .with_connection(|connection| {
                connection.query_row(
                    "SELECT state, concept_id, item_id, item_rotation, hypotheses, \
                            probe_records, probe_count, revision, content_version, \
                            reteach_decision \
                     FROM sessions WHERE id = 9",
                    [],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, Option<String>>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, String>(5)?,
                            row.get::<_, i64>(6)?,
                            row.get::<_, i64>(7)?,
                            row.get::<_, i64>(8)?,
                            row.get::<_, Option<String>>(9)?,
                        ))
                    },
                )
            })
            .expect("preserved v2 session row");
        assert_eq!(row.0, "reteach");
        assert_eq!(row.1.as_deref(), Some("product-rule"));
        assert_eq!(row.2, None);
        assert_eq!(row.3.as_deref(), Some("product-x-sin-x"));
        assert_eq!(row.4, r#"[{"errorId":"E2","conceptId":"product-rule"}]"#);
        assert_eq!(
            row.5,
            r#"[{"conceptId":"product-rule","outcome":"incorrect"},{"conceptId":"product-rule","outcome":"incorrect"}]"#
        );
        assert_eq!((row.6, row.7, row.8), (2, 6, 1));
        assert_eq!(
            row.9, None,
            "legacy rows preserve null decision without invention"
        );
        let history_counts = database
            .with_connection(|connection| {
                connection.query_row(
                    "SELECT (SELECT count(*) FROM attempts), \
                            (SELECT count(*) FROM mastery), \
                            (SELECT count(*) FROM mastery_events)",
                    [],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    },
                )
            })
            .expect("preserved v2 history counts");
        assert_eq!(history_counts, (1, 1, 1));
    }

    #[test]
    fn schema_contains_the_six_spec_tables_and_columns() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");

        let tables: Vec<String> = database
            .with_connection(|connection| {
                let mut statement = connection.prepare(
                    "SELECT name FROM sqlite_master \
                     WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
                )?;
                let rows = statement.query_map([], |row| row.get(0))?;
                rows.collect()
            })
            .expect("tables");

        assert_eq!(
            tables,
            vec![
                "attempts",
                "chunks",
                "documents",
                "mastery",
                "mastery_events",
                "sessions"
            ]
        );
        assert!(!tables.iter().any(|table| table == "concepts"));

        let expected: [(&str, &[&str]); 6] = [
            (
                "attempts",
                &[
                    "id",
                    "concept_id",
                    "exercise",
                    "answer",
                    "verdict",
                    "evidence",
                    "hint_level",
                    "error_ids",
                    "created_at",
                ],
            ),
            ("mastery", &["concept_id", "probability", "updated_at"]),
            (
                "mastery_events",
                &[
                    "id",
                    "attempt_id",
                    "concept_id",
                    "prior",
                    "posterior",
                    "param_version",
                ],
            ),
            (
                "sessions",
                &[
                    "id",
                    "state",
                    "concept_id",
                    "wrong_count",
                    "probe_count",
                    "updated_at",
                    "item_id",
                    "hint_level",
                    "item_rotation",
                    "hypotheses",
                    "probe_records",
                    "active_probe",
                    "revision",
                    "content_version",
                    "reteach_decision",
                ],
            ),
            ("documents", &["id", "name", "hash"]),
            (
                "chunks",
                &["id", "document_id", "page", "heading", "text", "embedding"],
            ),
        ];

        for (table, expected_columns) in expected {
            assert_eq!(
                column_names(&database, table),
                expected_columns
                    .iter()
                    .map(|column| (*column).to_owned())
                    .collect::<Vec<_>>(),
                "columns of {table}"
            );
        }
    }

    #[test]
    fn probability_constraints_reject_out_of_range_values() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");

        for probability in [-0.1_f64, 1.5_f64] {
            let result = database.with_connection(|connection| {
                connection.execute(
                    "INSERT INTO mastery (concept_id, probability) VALUES ('c1', ?1)",
                    [probability],
                )
            });
            assert!(
                result.is_err(),
                "probability {probability} must be rejected"
            );
        }

        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO mastery (concept_id, probability) VALUES ('c1', 0.5)",
                    [],
                )?;
                Ok(())
            })
            .expect("valid probability");
    }

    #[test]
    fn mastery_event_probabilities_reject_out_of_range_values() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");

        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO attempts (concept_id, exercise, answer, verdict) \
                     VALUES ('c1', '{}', '{}', '{}')",
                    [],
                )?;
                Ok(())
            })
            .expect("insert attempt");

        for (prior, posterior) in [(-0.1_f64, 0.5_f64), (0.5_f64, 1.1_f64)] {
            let result = database.with_connection(|connection| {
                connection.execute(
                    "INSERT INTO mastery_events \
                     (attempt_id, concept_id, prior, posterior, param_version) \
                     VALUES (1, 'c1', ?1, ?2, 'v1')",
                    [prior, posterior],
                )
            });
            assert!(
                result.is_err(),
                "prior {prior} and posterior {posterior} must be rejected"
            );
        }
    }

    #[test]
    fn counter_constraints_reject_negative_values() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");

        let attempt = database.with_connection(|connection| {
            connection.execute(
                "INSERT INTO attempts \
                 (concept_id, exercise, answer, verdict, hint_level) \
                 VALUES ('c1', '{}', '{}', '{}', -1)",
                [],
            )
        });
        assert!(attempt.is_err(), "negative hint level must be rejected");

        let session_wrong = database.with_connection(|connection| {
            connection.execute(
                "INSERT INTO sessions (state, wrong_count) VALUES ('present', -1)",
                [],
            )
        });
        assert!(
            session_wrong.is_err(),
            "negative wrong count must be rejected"
        );

        let session_probe = database.with_connection(|connection| {
            connection.execute(
                "INSERT INTO sessions (state, probe_count) VALUES ('present', -1)",
                [],
            )
        });
        assert!(
            session_probe.is_err(),
            "negative probe count must be rejected"
        );

        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO sessions (state, wrong_count, probe_count) \
                     VALUES ('present', 0, 0)",
                    [],
                )?;
                Ok(())
            })
            .expect("zero counters are valid");
    }

    #[test]
    fn document_hash_is_unique() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");
        insert_document(&database, "same-hash");

        let duplicate = database.with_connection(|connection| {
            connection.execute(
                "INSERT INTO documents (name, hash) VALUES ('other', 'same-hash')",
                [],
            )
        });
        assert!(duplicate.is_err(), "duplicate hash must be rejected");
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");

        let event = database.with_connection(|connection| {
            connection.execute(
                "INSERT INTO mastery_events \
                 (attempt_id, concept_id, prior, posterior, param_version) \
                 VALUES (999, 'c1', 0.3, 0.4, 'v1')",
                [],
            )
        });
        assert!(event.is_err(), "mastery event needs an existing attempt");

        let chunk = database.with_connection(|connection| {
            connection.execute(
                "INSERT INTO chunks (document_id, text) VALUES (999, 'text')",
                [],
            )
        });
        assert!(chunk.is_err(), "chunk needs an existing document");
    }

    #[test]
    fn chunk_optional_fields_accept_null_and_blob_values() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");
        insert_document(&database, "doc-hash");

        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO chunks (document_id, page, heading, text, embedding) \
                     VALUES (1, NULL, NULL, 'body', NULL)",
                    [],
                )?;
                Ok(())
            })
            .expect("null page, heading and embedding");

        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO chunks (document_id, page, heading, text, embedding) \
                     VALUES (1, 2, 'Heading', 'body', ?1)",
                    [vec![1_u8, 2, 3]],
                )?;
                Ok(())
            })
            .expect("blob embedding");
    }

    #[test]
    fn fts5_supports_a_real_match_query() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");

        database
            .with_connection(|connection| {
                connection.execute_batch("CREATE VIRTUAL TABLE temp.notes USING fts5(body);")?;
                connection.execute(
                    "INSERT INTO temp.notes(body) VALUES ('dao ham cua x binh phuong')",
                    [],
                )?;
                let matches: i64 = connection.query_row(
                    "SELECT count(*) FROM temp.notes WHERE body MATCH 'dao'",
                    [],
                    |row| row.get(0),
                )?;
                assert_eq!(matches, 1);
                connection.execute_batch("DROP TABLE temp.notes;")?;
                Ok(())
            })
            .expect("fts5 match");
    }

    #[test]
    fn corrupt_file_reports_corrupt_and_is_not_modified() {
        let (directory, path) = temporary_database();
        let original = b"this is definitely not a sqlite database".to_vec();
        std::fs::write(&path, &original).expect("write corrupt file");

        let error = Database::open(&path).expect_err("corrupt database");
        assert_eq!(error.code(), "DB_CORRUPT");

        let after = std::fs::read(&path).expect("read corrupt file");
        assert_eq!(after, original, "corrupt file must not be modified");
        drop(directory);
    }

    #[test]
    fn newer_schema_reports_unsupported_and_preserves_data() {
        let (_directory, path) = temporary_database();
        {
            let database = Database::open(&path).expect("open database");
            insert_document(&database, "keep-me");
        }

        {
            let raw = Connection::open(&path).expect("raw open");
            raw.pragma_update(None, "user_version", 999)
                .expect("set user_version");
        }

        let error = Database::open(&path).expect_err("newer schema");
        match error {
            DbError::SchemaUnsupported { found, supported } => {
                assert_eq!(found, 999);
                assert_eq!(supported, SCHEMA_VERSION);
            }
            other => panic!("unexpected error: {other:?}"),
        }

        let raw = Connection::open(&path).expect("raw reopen");
        let version: i64 = raw
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .expect("user_version");
        let count: i64 = raw
            .query_row("SELECT count(*) FROM documents", [], |row| row.get(0))
            .expect("count documents");
        assert_eq!(version, 999, "version must be preserved");
        assert_eq!(count, 1, "data must be preserved");
    }

    #[test]
    fn newer_schema_with_different_journal_mode_is_not_modified() {
        let (_directory, path) = temporary_database();
        {
            let database = Database::open(&path).expect("open database");
            insert_document(&database, "keep-me");
        }

        {
            let raw = Connection::open(&path).expect("raw open");
            let mode: String = raw
                .pragma_update_and_check(None, "journal_mode", "DELETE", |row| row.get(0))
                .expect("switch to delete journal");
            assert_eq!(mode.to_ascii_lowercase(), "delete");
            raw.pragma_update(None, "user_version", 999)
                .expect("set user_version");
        }

        let before = std::fs::read(&path).expect("read before open");
        let error = Database::open(&path).expect_err("newer schema");
        assert_eq!(error.code(), "DB_SCHEMA_UNSUPPORTED");
        let after = std::fs::read(&path).expect("read after open");

        assert_eq!(
            before, after,
            "rejecting a newer schema must not modify the database file"
        );
    }

    #[test]
    fn busy_database_returns_bounded_busy_error() {
        let (_directory, path) = temporary_database();
        let options = DatabaseOptions {
            busy_timeout: Duration::from_millis(100),
        };
        let database = Database::open_with_options(&path, options).expect("open database");

        let blocker = Connection::open(&path).expect("blocker connection");
        blocker
            .execute_batch("BEGIN IMMEDIATE;")
            .expect("hold write lock");

        let result = database.with_connection(|connection| {
            connection.execute(
                "INSERT INTO documents (name, hash) VALUES ('doc', 'busy-hash')",
                [],
            )
        });
        let error = result.expect_err("locked database must fail");
        assert_eq!(error.code(), "DB_BUSY");

        blocker.execute_batch("ROLLBACK;").expect("release lock");
        drop(blocker);

        database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO documents (name, hash) VALUES ('doc', 'busy-hash')",
                    [],
                )?;
                Ok(())
            })
            .expect("write succeeds after the lock is released");
    }

    #[test]
    fn attempt_defaults_utc_timestamp() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");

        let created_at: String = database
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO attempts (concept_id, exercise, answer, verdict) \
                     VALUES ('c1', '{}', '{}', '{}')",
                    [],
                )?;
                connection.query_row("SELECT created_at FROM attempts", [], |row| row.get(0))
            })
            .expect("created_at");

        assert!(created_at.ends_with('Z'), "UTC timestamps end with Z");
    }

    #[test]
    fn open_failure_is_typed() {
        let (directory, _path) = temporary_database();
        let blocking_file = directory.path().join("blocking-file");
        std::fs::write(&blocking_file, b"x").expect("write file");

        let error = Database::open(&blocking_file.join("nested.sqlite3"))
            .expect_err("a file cannot contain a database directory");
        assert_eq!(error.code(), "DB_OPEN_FAILED");
    }

    #[test]
    fn with_connection_exposes_the_same_file() {
        let (_directory, path) = temporary_database();
        let database = Database::open(&path).expect("open database");
        let path_from_connection = database
            .with_connection(|connection| Ok(connection.path().map(PathBuf::from)))
            .expect("connection path");
        assert_eq!(path_from_connection.as_deref(), Some(path.as_path()));
    }
}
