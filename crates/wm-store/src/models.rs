//! Installed and downloading models (FR-MOD-02, FR-MOD-03).

use sqlx::Row;
use wm_types::{AppResult, ModelRole};

use crate::{internal, Store};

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
        sqlx::query(
            "INSERT INTO model (id, role, engine, size_bytes, sha256, status) VALUES (?, ?, 'builtin', ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET status = excluded.status, error_code = NULL",
        )
        .bind(id)
        .bind(role_str(role))
        .bind(size_bytes as i64)
        .bind(sha256)
        .bind(status)
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        Ok(())
    }

    pub async fn set_model_status(
        &self,
        id: &str,
        status: &str,
        path: Option<&str>,
        error_code: Option<&str>,
    ) -> AppResult<()> {
        sqlx::query(
            "UPDATE model SET status = ?, path = COALESCE(?, path), error_code = ? WHERE id = ?",
        )
        .bind(status)
        .bind(path)
        .bind(error_code)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        Ok(())
    }

    pub async fn remove_model(&self, id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM model WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }

    /// A restart interrupts downloads; they become `paused` and continue from the `.part` file on request.
    pub async fn pause_stale_downloads(&self) -> AppResult<()> {
        sqlx::query("UPDATE model SET status = 'paused' WHERE status = 'downloading'")
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }

    pub async fn list_models(&self) -> AppResult<Vec<ModelRow>> {
        let rows = sqlx::query(
            "SELECT id, role, engine, path, size_bytes, status, error_code FROM model ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| ModelRow {
                id: r.get("id"),
                role: match r.get::<String, _>("role").as_str() {
                    "embed" => ModelRole::Embed,
                    "rerank" => ModelRole::Rerank,
                    _ => ModelRole::Answer,
                },
                engine: r.get("engine"),
                path: r.get("path"),
                size_bytes: r.get::<Option<i64>, _>("size_bytes").unwrap_or(0) as u64,
                status: r.get("status"),
                error_code: r.get("error_code"),
            })
            .collect())
    }
}
