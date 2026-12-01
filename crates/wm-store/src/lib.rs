//! Persistence: SQLite in WAL mode with migrations, the typed `settings.json`, and the agent
//! client and activity tables. Later milestones add collections, files, threads and jobs on top
//! of the same pool (their tables already exist from migration 0001).

mod agents;
mod library;
mod models;
mod search;
mod settings;
mod threads;

pub use agents::ClientKey;
pub use library::{FileRow, NewPassage};
pub use models::ModelRow;
pub use search::{fts_query, PassageRef, ToEmbed};
pub use settings::SettingsFile;
pub use threads::{CitationRow, MessageRow};

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use rusqlite;
use rusqlite::{Connection, OpenFlags};
use wm_types::{AppError, ErrorCode};

pub(crate) fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Internal, e.to_string())
}

/// Unix seconds.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// A fresh ULID, the id format of every table.
pub fn new_id() -> String {
    ulid::Ulid::new().to_string()
}

/// Migrations in order. Each is applied once, in its own transaction, and the version is recorded in
/// SQLite's `user_version`, so a crash never leaves a half-applied migration and reopening is a no-op.
/// (Our own tiny runner keeps sqlx's compile-time macros, and the database drivers they drag into
/// `Cargo.lock`, out of the build.)
const MIGRATIONS: &[(&str, &str)] = &[
    ("0001_init", include_str!("../migrations/0001_init.sql")),
    ("0002_agents", include_str!("../migrations/0002_agents.sql")),
    (
        "0003_library",
        include_str!("../migrations/0003_library.sql"),
    ),
    ("0004_models", include_str!("../migrations/0004_models.sql")),
    ("0005_search", include_str!("../migrations/0005_search.sql")),
    (
        "0006_vector_ledger",
        include_str!("../migrations/0006_vector_ledger.sql"),
    ),
];

fn migrate(conn: &mut Connection) -> Result<(), AppError> {
    let mut current: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(internal)?;
    // Databases made by development builds before the move from sqlx to rusqlite keep their applied
    // migrations in `_sqlx_migrations` (same files, same numbers). Adopt that state instead of
    // replaying from 0001, then drop the old bookkeeping table.
    if current == 0 {
        let has_sqlx: bool = conn
            .query_row(
                "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = '_sqlx_migrations'",
                [],
                |r| r.get(0),
            )
            .map_err(internal)?;
        if has_sqlx {
            let applied: i64 = conn
                .query_row(
                    "SELECT coalesce(max(version), 0) FROM _sqlx_migrations WHERE success = 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(internal)?;
            let tx = conn.transaction().map_err(internal)?;
            tx.execute_batch(&format!(
                "PRAGMA user_version = {applied}; DROP TABLE _sqlx_migrations;"
            ))
            .map_err(internal)?;
            tx.commit().map_err(internal)?;
            current = applied;
        }
    }
    for (i, (name, sql)) in MIGRATIONS.iter().enumerate() {
        let version = i as i64 + 1;
        if version <= current {
            continue;
        }
        let tx = conn.transaction().map_err(internal)?;
        tx.execute_batch(sql)
            .map_err(|e| internal(format!("migration {name}: {e}")))?;
        // PRAGMA can't take a bound parameter; `version` is our own integer.
        tx.execute_batch(&format!("PRAGMA user_version = {version}"))
            .map_err(internal)?;
        tx.commit().map_err(internal)?;
    }
    Ok(())
}

/// How many idle connections are kept; more are opened under load and closed again afterwards.
const IDLE_CONNECTIONS: usize = 4;

struct Inner {
    path: PathBuf,
    idle: Mutex<Vec<Connection>>,
}

/// A handle to the database. SQLite calls are blocking, so every query runs on a blocking thread
/// (`run`) with a connection from a tiny pool; the public methods stay `async`.
#[derive(Clone)]
pub struct Store {
    inner: Arc<Inner>,
}

fn open_connection(path: &Path) -> Result<Connection, AppError> {
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(internal)?;
    conn.busy_timeout(Duration::from_secs(10))
        .map_err(internal)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;",
    )
    .map_err(internal)?;
    Ok(conn)
}

impl Store {
    /// Open (creating if needed) `wisemann.db` and apply pending migrations. A crash never leaves a
    /// half-applied migration: each one runs in a transaction.
    pub async fn open(path: &Path) -> Result<Store, AppError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(internal)?;
        }
        let path = path.to_owned();
        let mut conn = {
            let path = path.clone();
            tokio::task::spawn_blocking(move || open_connection(&path))
                .await
                .map_err(internal)??
        };
        let conn = tokio::task::spawn_blocking(move || migrate(&mut conn).map(|_| conn))
            .await
            .map_err(internal)??;
        Ok(Store {
            inner: Arc::new(Inner {
                path,
                idle: Mutex::new(vec![conn]),
            }),
        })
    }

    /// Run `f` on a blocking thread with a connection.
    pub async fn run<T, F>(&self, f: F) -> Result<T, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let inner = self.inner.clone();
        tokio::task::spawn_blocking(move || {
            let pooled = inner.idle.lock().unwrap_or_else(|e| e.into_inner()).pop();
            let mut conn = match pooled {
                Some(c) => c,
                None => open_connection(&inner.path)?,
            };
            let out = f(&mut conn);
            let mut idle = inner.idle.lock().unwrap_or_else(|e| e.into_inner());
            if idle.len() < IDLE_CONNECTIONS {
                idle.push(conn);
            }
            out.map_err(internal)
        })
        .await
        .map_err(internal)?
    }

    /// Run `f` and let it decide the error (for callers that map constraint violations).
    pub(crate) async fn run_raw<T, F>(&self, f: F) -> Result<rusqlite::Result<T>, AppError>
    where
        T: Send + 'static,
        F: FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        self.run(move |c| Ok(f(c))).await
    }

    /// Close the idle connections (flushes the WAL). Used before deleting the database.
    pub async fn close(&self) {
        self.inner
            .idle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn open_temp() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("wisemann.db")).await.unwrap();
        (dir, store)
    }

    /// A database left by a build that still used sqlx (migrations 1 and 2 applied, `user_version` 0)
    /// opens, gets the later migrations and keeps its data.
    #[tokio::test]
    async fn a_database_from_the_sqlx_era_is_adopted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wisemann.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(MIGRATIONS[0].1).unwrap();
            conn.execute_batch(MIGRATIONS[1].1).unwrap();
            conn.execute_batch(
                "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT, success BOOLEAN);
                 INSERT INTO _sqlx_migrations VALUES (1, 'init', 1), (2, 'agents', 1);
                 INSERT INTO collection (id, name, created_at, updated_at, embed_model_id) VALUES ('c1', 'Old', 0, 0, 'm');",
            )
            .unwrap();
        }
        let store = Store::open(&path).await.unwrap();
        let (version, sqlx_left, kept): (i64, i64, i64) = store
            .run(|c| {
                Ok((
                    c.query_row("PRAGMA user_version", [], |r| r.get(0))?,
                    c.query_row(
                        "SELECT count(*) FROM sqlite_master WHERE name = '_sqlx_migrations'",
                        [],
                        |r| r.get(0),
                    )?,
                    c.query_row("SELECT count(*) FROM collection WHERE id = 'c1'", [], |r| r.get(0))?,
                ))
            })
            .await
            .unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        assert_eq!((sqlx_left, kept), (0, 1));
    }

    #[tokio::test]
    async fn migrations_create_the_spec_schema() {
        let (_d, s) = open_temp().await;
        let names: Vec<String> = s
            .run(|c| {
                c.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?
                    .query_map([], |r| r.get(0))?
                    .collect()
            })
            .await
            .unwrap();
        for t in [
            "collection",
            "source",
            "file",
            "passage",
            "thread",
            "message",
            "citation",
            "message_fts",
            "model",
            "job",
            "agent_client",
            "agent_activity",
        ] {
            assert!(names.iter().any(|n| n == t), "missing table {t}: {names:?}");
        }
    }

    #[tokio::test]
    async fn the_schema_version_is_recorded_and_reopening_applies_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wisemann.db");
        let s = Store::open(&path).await.unwrap();
        let v: i64 = s
            .run(|c| c.query_row("PRAGMA user_version", [], |r| r.get(0)))
            .await
            .unwrap();
        assert_eq!(v, MIGRATIONS.len() as i64);
        s.close().await;
        // Opening again applies nothing (it would fail with "table already exists" otherwise).
        Store::open(&path).await.unwrap();
    }

    #[tokio::test]
    async fn reopening_is_idempotent_and_uses_wal() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wisemann.db");
        Store::open(&path).await.unwrap().close().await;
        let s = Store::open(&path).await.unwrap();
        let mode: String = s
            .run(|c| c.query_row("PRAGMA journal_mode", [], |r| r.get(0)))
            .await
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[tokio::test]
    async fn deleting_a_collection_cascades_but_nothing_else() {
        let (_d, s) = open_temp().await;
        let counts = s
            .run(|c| {
                c.execute_batch(
                    "INSERT INTO collection VALUES ('c1','A',1,1,1,'bge-m3-q8_0');
                     INSERT INTO source VALUES ('s1','c1','/x',NULL,'folder',1,1);
                     INSERT INTO file VALUES ('f1','s1','/x/a.pdf','application/pdf',1,1,'h','ok',NULL,1,1);
                     INSERT INTO passage (id,file_id,ordinal,page,section,char_start,char_end,token_count) VALUES ('p1','f1',0,1,NULL,0,10,3);
                     INSERT INTO thread VALUES ('t1','c1','q',1);
                     INSERT INTO message VALUES ('m1','t1','user','hi','complete',NULL,NULL,1);
                     DELETE FROM collection WHERE id='c1';",
                )?;
                let mut out = vec![];
                for t in ["source", "file", "passage", "thread", "message"] {
                    let n: i64 =
                        c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0))?;
                    out.push((t, n));
                }
                Ok(out)
            })
            .await
            .unwrap();
        for (t, n) in counts {
            assert_eq!(n, 0, "{t} should cascade (FR-COL-01)");
        }
    }

    #[tokio::test]
    async fn history_search_follows_messages() {
        let (_d, s) = open_temp().await;
        s.run(|c| {
            c.execute_batch(
                "INSERT INTO collection VALUES ('c1','A',1,1,1,'m');
                 INSERT INTO thread VALUES ('t1','c1','q',1);
                 INSERT INTO message VALUES ('m1','t1','user','uncapped liability clause','complete',NULL,NULL,1);",
            )
        })
        .await
        .unwrap();
        let hit = || async {
            s.run(|c| {
                c.query_row(
                    "SELECT COUNT(*) FROM message_fts f JOIN message m ON m.rowid = f.rowid WHERE message_fts MATCH 'liability'",
                    [],
                    |r| r.get::<_, i64>(0),
                )
            })
            .await
            .unwrap()
        };
        assert_eq!(hit().await, 1);
        s.run(|c| {
            c.execute(
                "UPDATE message SET content='something else' WHERE id='m1'",
                [],
            )
        })
        .await
        .unwrap();
        assert_eq!(hit().await, 0);
        s.run(|c| c.execute("DELETE FROM message WHERE id='m1'", []))
            .await
            .unwrap();
    }
}
