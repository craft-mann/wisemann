//! Threads, messages and citations (FR-HIS-*, FR-ASK-08).

use sqlx::Row;
use wm_types::{AppError, AppResult, ErrorCode, ThreadSummary};

use crate::{internal, new_id, now, Store};

/// A stored citation row.
#[derive(Debug, Clone)]
pub struct CitationRow {
    pub n: u32,
    pub passage_id: String,
    pub file_sha256: String,
    pub span_start: u32,
    pub span_end: u32,
    pub verified: bool,
}

#[derive(Debug, Clone)]
pub struct MessageRow {
    pub id: String,
    pub role: String,
    pub content: String,
    pub status: String,
    pub created_at: i64,
}

impl Store {
    pub async fn create_thread(&self, collection_id: &str, title: &str) -> AppResult<String> {
        let id = new_id();
        sqlx::query(
            "INSERT INTO thread (id, collection_id, title, created_at) VALUES (?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(collection_id)
        .bind(title.chars().take(120).collect::<String>())
        .bind(now())
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        Ok(id)
    }

    pub async fn thread_collection(&self, thread_id: &str) -> AppResult<String> {
        let r: Option<(String,)> = sqlx::query_as("SELECT collection_id FROM thread WHERE id = ?")
            .bind(thread_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(internal)?;
        r.map(|r| r.0)
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "thread"))
    }

    pub async fn add_message(
        &self,
        thread_id: &str,
        role: &str,
        content: &str,
        status: &str,
        model_id: Option<&str>,
        latency_ms: Option<u64>,
    ) -> AppResult<String> {
        let id = new_id();
        sqlx::query("INSERT INTO message (id, thread_id, role, content, status, model_id, latency_ms, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(&id)
            .bind(thread_id)
            .bind(role)
            .bind(content)
            .bind(status)
            .bind(model_id)
            .bind(latency_ms.map(|l| l as i64))
            .bind(now())
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(id)
    }

    pub async fn add_citations(&self, message_id: &str, rows: &[CitationRow]) -> AppResult<()> {
        for c in rows {
            sqlx::query("INSERT INTO citation (message_id, n, passage_id, file_sha256, span_start, span_end, verified) VALUES (?, ?, ?, ?, ?, ?, ?)")
                .bind(message_id)
                .bind(c.n as i64)
                .bind(&c.passage_id)
                .bind(&c.file_sha256)
                .bind(c.span_start as i64)
                .bind(c.span_end as i64)
                .bind(c.verified as i64)
                .execute(&self.pool)
                .await
                .map_err(internal)?;
        }
        Ok(())
    }

    pub async fn list_threads(
        &self,
        collection_id: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<ThreadSummary>> {
        let rows = sqlx::query(
            "SELECT t.id, t.collection_id, t.title, t.created_at,
                    (SELECT COUNT(*) FROM message m WHERE m.thread_id = t.id) AS n
             FROM thread t WHERE ?1 IS NULL OR t.collection_id = ?1 ORDER BY t.created_at DESC, t.id DESC LIMIT ?2",
        )
        .bind(collection_id)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows.iter().map(summary).collect())
    }

    pub async fn thread_summary(&self, id: &str) -> AppResult<ThreadSummary> {
        let r = sqlx::query(
            "SELECT t.id, t.collection_id, t.title, t.created_at,
                    (SELECT COUNT(*) FROM message m WHERE m.thread_id = t.id) AS n
             FROM thread t WHERE t.id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "thread"))?;
        Ok(summary(&r))
    }

    pub async fn thread_messages(&self, thread_id: &str) -> AppResult<Vec<MessageRow>> {
        let rows = sqlx::query("SELECT id, role, content, status, created_at FROM message WHERE thread_id = ? ORDER BY created_at, rowid")
            .bind(thread_id)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| MessageRow {
                id: r.get("id"),
                role: r.get("role"),
                content: r.get("content"),
                status: r.get("status"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    pub async fn message_citations(&self, message_id: &str) -> AppResult<Vec<CitationRow>> {
        let rows = sqlx::query("SELECT n, passage_id, file_sha256, span_start, span_end, verified FROM citation WHERE message_id = ? ORDER BY n")
            .bind(message_id)
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| CitationRow {
                n: r.get::<i64, _>("n") as u32,
                passage_id: r.get("passage_id"),
                file_sha256: r.get("file_sha256"),
                span_start: r.get::<i64, _>("span_start") as u32,
                span_end: r.get::<i64, _>("span_end") as u32,
                verified: r.get::<i64, _>("verified") != 0,
            })
            .collect())
    }

    /// Full-text search over history (FR-HIS-02): threads with a matching message, newest first.
    pub async fn search_threads(&self, query: &str, limit: u32) -> AppResult<Vec<ThreadSummary>> {
        let Some(q) = crate::fts_query(query) else {
            return Ok(vec![]);
        };
        let rows = sqlx::query(
            "SELECT t.id, t.collection_id, t.title, t.created_at,
                    (SELECT COUNT(*) FROM message m2 WHERE m2.thread_id = t.id) AS n
             FROM thread t WHERE t.id IN (
               SELECT m.thread_id FROM message_fts f JOIN message m ON m.rowid = f.rowid WHERE message_fts MATCH ?1)
             ORDER BY t.created_at DESC LIMIT ?2",
        )
        .bind(q)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows.iter().map(summary).collect())
    }

    pub async fn delete_thread(&self, id: &str) -> AppResult<()> {
        let n = sqlx::query("DELETE FROM thread WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?
            .rows_affected();
        if n == 0 {
            return Err(AppError::new(ErrorCode::NotFound, "thread"));
        }
        Ok(())
    }
}

fn summary(r: &sqlx::sqlite::SqliteRow) -> ThreadSummary {
    ThreadSummary {
        id: r.get("id"),
        collection_id: r.get("collection_id"),
        title: r.get("title"),
        created_at: r.get("created_at"),
        messages: r.get::<i64, _>("n") as u32,
    }
}
