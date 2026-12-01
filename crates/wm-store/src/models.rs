//! Installed and downloading models (FR-MOD-02, FR-MOD-03).

use rusqlite::params;
use wm_types::{AppResult, ModelRole};

use crate::Store;

#[derive(Debug, Clone)]
pub struct ModelRow {
    pub id: String,
    pub role: ModelRole,
    pub engine: String,
    pub path: Option<String>,
    pub size_bytes: u64,
    pub status: String,
    pub error_code: Option<String>,
}

fn role_str(r: ModelRole) -> &'static str {
    match r {
        ModelRole::Answer => "answer",
        ModelRole::Embed => "embed",
        ModelRole::Rerank => "rerank",
    }
}

impl Store {
    pub async fn upsert_model(
        &self,
        id: &str,
        role: ModelRole,
        size_bytes: u64,
        sha256: &str,
        status: &str,
    ) -> AppResult<()> {
        let (id, sha256, status) = (id.to_owned(), sha256.to_owned(), status.to_owned());
        self.run(move |c| {
            c.execute(
                "INSERT INTO model (id, role, engine, size_bytes, sha256, status) VALUES (?, ?, 'builtin', ?, ?, ?)
                 ON CONFLICT(id) DO UPDATE SET status = excluded.status, error_code = NULL",
                params![id, role_str(role), size_bytes as i64, sha256, status],
            )
        })
        .await?;
        Ok(())
    }

    pub async fn set_model_status(
        &self,
        id: &str,
        status: &str,
        path: Option<&str>,
        error_code: Option<&str>,
    ) -> AppResult<()> {
        let (id, status) = (id.to_owned(), status.to_owned());
        let (path, error_code) = (path.map(str::to_owned), error_code.map(str::to_owned));
        self.run(move |c| {
            c.execute(
                "UPDATE model SET status = ?, path = COALESCE(?, path), error_code = ? WHERE id = ?",
                params![status, path, error_code, id],
            )
        })
        .await?;
        Ok(())
    }

    pub async fn remove_model(&self, id: &str) -> AppResult<()> {
        let id = id.to_owned();
        self.run(move |c| c.execute("DELETE FROM model WHERE id = ?", params![id]))
            .await?;
        Ok(())
    }

    /// A restart interrupts downloads; they become `paused` and continue from the `.part` file on request.
    pub async fn pause_stale_downloads(&self) -> AppResult<()> {
        self.run(|c| {
            c.execute(
                "UPDATE model SET status = 'paused' WHERE status = 'downloading'",
                [],
            )
        })
        .await?;
        Ok(())
    }

    pub async fn list_models(&self) -> AppResult<Vec<ModelRow>> {
        self.run(|c| {
            c.prepare("SELECT id, role, engine, path, size_bytes, status, error_code FROM model ORDER BY id")?
                .query_map([], |r| {
                    Ok(ModelRow {
                        id: r.get("id")?,
                        role: match r.get::<_, String>("role")?.as_str() {
                            "embed" => ModelRole::Embed,
                            "rerank" => ModelRole::Rerank,
                            _ => ModelRole::Answer,
                        },
                        engine: r.get("engine")?,
                        path: r.get("path")?,
                        size_bytes: r.get::<_, Option<i64>>("size_bytes")?.unwrap_or(0) as u64,
                        status: r.get("status")?,
                        error_code: r.get("error_code")?,
                    })
                })?
                .collect()
        })
        .await
    }
}
