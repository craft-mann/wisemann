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
pub use search::{fts_query, PassageRef};
pub use settings::SettingsFile;
pub use threads::{CitationRow, MessageRow};

use std::path::Path;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::SqlitePool;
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
];

async fn migrate(pool: &SqlitePool) -> Result<(), AppError> {
    let (current,): (i64,) = sqlx::query_as("PRAGMA user_version")
        .fetch_one(pool)
        .await
        .map_err(internal)?;
    for (i, (name, sql)) in MIGRATIONS.iter().enumerate() {
        let version = i as i64 + 1;
        if version <= current {
            continue;
        }
        let mut tx = pool.begin().await.map_err(internal)?;
        sqlx::raw_sql(*sql)
            .execute(&mut *tx)
            .await
            .map_err(|e| internal(format!("migration {name}: {e}")))?;
        // PRAGMA can't take a bound parameter; `version` is our own integer.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "PRAGMA user_version = {version}"
        )))
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
    }
    Ok(())
}

#[derive(Clone)]
pub struct Store {
    pub(crate) pool: SqlitePool,
}

impl Store {
    /// Open (creating if needed) `wisemann.db` and apply pending migrations. A crash never leaves a
    /// half-applied migration: sqlx runs each one in a transaction.
    pub async fn open(path: &Path) -> Result<Store, AppError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(internal)?;
        }
        let opts = SqliteConnectOptions::from_str("sqlite://")
            .map_err(internal)?
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await
            .map_err(internal)?;
        migrate(&pool).await?;
        Ok(Store { pool })
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Close the pool (flushes the WAL). Used before deleting the database.
    pub async fn close(&self) {
        self.pool.close().await;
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

    #[tokio::test]
    async fn migrations_create_the_spec_schema() {
        let (_d, s) = open_temp().await;
        let names: Vec<(String,)> =
            sqlx::query_as("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
                .fetch_all(s.pool())
                .await
                .unwrap();
        let names: Vec<_> = names.into_iter().map(|r| r.0).collect();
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
        let (v,): (i64,) = sqlx::query_as("PRAGMA user_version")
            .fetch_one(s.pool())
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
        let (mode,): (String,) = sqlx::query_as("PRAGMA journal_mode")
            .fetch_one(s.pool())
            .await
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[tokio::test]
    async fn deleting_a_collection_cascades_but_nothing_else() {
        let (_d, s) = open_temp().await;
        let p = s.pool();
        sqlx::query("INSERT INTO collection VALUES ('c1','A',1,1,1,'bge-m3-q8_0')")
            .execute(p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO source VALUES ('s1','c1','/x',NULL,'folder',1,1)")
            .execute(p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO file VALUES ('f1','s1','/x/a.pdf','application/pdf',1,1,'h','ok',NULL,1,1)").execute(p).await.unwrap();
        sqlx::query("INSERT INTO passage (id,file_id,ordinal,page,section,char_start,char_end,token_count) VALUES ('p1','f1',0,1,NULL,0,10,3)")
            .execute(p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO thread VALUES ('t1','c1','q',1)")
            .execute(p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO message VALUES ('m1','t1','user','hi','complete',NULL,NULL,1)")
            .execute(p)
            .await
            .unwrap();
        sqlx::query("DELETE FROM collection WHERE id='c1'")
            .execute(p)
            .await
            .unwrap();
        for t in ["source", "file", "passage", "thread", "message"] {
            let (n,): (i64,) =
                sqlx::query_as(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {t}")))
                    .fetch_one(p)
                    .await
                    .unwrap();
            assert_eq!(n, 0, "{t} should cascade (FR-COL-01)");
        }
    }

    #[tokio::test]
    async fn history_search_follows_messages() {
        let (_d, s) = open_temp().await;
        let p = s.pool();
        sqlx::query("INSERT INTO collection VALUES ('c1','A',1,1,1,'m')")
            .execute(p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO thread VALUES ('t1','c1','q',1)")
            .execute(p)
            .await
            .unwrap();
        sqlx::query("INSERT INTO message VALUES ('m1','t1','user','uncapped liability clause','complete',NULL,NULL,1)").execute(p).await.unwrap();
        let hit = || async {
            sqlx::query_as::<_, (String,)>(
                "SELECT m.id FROM message_fts f JOIN message m ON m.rowid = f.rowid WHERE message_fts MATCH 'liability'",
            )
            .fetch_all(p)
            .await
            .unwrap()
        };
        assert_eq!(hit().await.len(), 1);
        sqlx::query("UPDATE message SET content='something else' WHERE id='m1'")
            .execute(p)
            .await
            .unwrap();
        assert_eq!(hit().await.len(), 0);
        sqlx::query("DELETE FROM message WHERE id='m1'")
            .execute(p)
            .await
            .unwrap();
    }
}
