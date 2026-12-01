//! Threads, messages and citations (FR-HIS-*, FR-ASK-08).

use rusqlite::{params, OptionalExtension};
use wm_types::{AppError, AppResult, ErrorCode, ThreadSummary};

use crate::{new_id, now, Store};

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

fn s(v: &str) -> String {
    v.to_owned()
}

const SUMMARY: &str = "SELECT t.id, t.collection_id, t.title, t.created_at,
                    (SELECT COUNT(*) FROM message m WHERE m.thread_id = t.id) AS n,
                    (SELECT COUNT(*) FROM citation ci JOIN message m ON m.id = ci.message_id WHERE m.thread_id = t.id) AS cites,
                    COALESCE((SELECT m.status = 'not_found' FROM message m WHERE m.thread_id = t.id AND m.role = 'assistant'
                              ORDER BY m.created_at DESC, m.rowid DESC LIMIT 1), 0) AS nf
                    FROM thread t";

impl Store {
    pub async fn create_thread(&self, collection_id: &str, title: &str) -> AppResult<String> {
        let id = new_id();
        let (cid, title, id2) = (
            s(collection_id),
            title.chars().take(120).collect::<String>(),
            id.clone(),
        );
        self.run(move |c| {
            c.execute(
                "INSERT INTO thread (id, collection_id, title, created_at) VALUES (?, ?, ?, ?)",
                params![id2, cid, title, now()],
            )
        })
        .await?;
        Ok(id)
    }

    pub async fn thread_collection(&self, thread_id: &str) -> AppResult<String> {
        let t = s(thread_id);
        self.run(move |c| {
            c.query_row(
                "SELECT collection_id FROM thread WHERE id = ?",
                params![t],
                |r| r.get(0),
            )
            .optional()
        })
        .await?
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
        let (id2, t, role, content, status) =
            (id.clone(), s(thread_id), s(role), s(content), s(status));
        let model_id = model_id.map(str::to_owned);
        self.run(move |c| {
            c.execute(
                "INSERT INTO message (id, thread_id, role, content, status, model_id, latency_ms, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                params![id2, t, role, content, status, model_id, latency_ms.map(|l| l as i64), now()],
            )
        })
        .await?;
        Ok(id)
    }

    pub async fn add_citations(&self, message_id: &str, rows: &[CitationRow]) -> AppResult<()> {
        let (m, rows) = (s(message_id), rows.to_vec());
        self.run(move |c| {
            let tx = c.transaction()?;
            for r in &rows {
                tx.execute(
                    "INSERT INTO citation (message_id, n, passage_id, file_sha256, span_start, span_end, verified) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    params![m, r.n as i64, r.passage_id, r.file_sha256, r.span_start as i64, r.span_end as i64, r.verified as i64],
                )?;
            }
            tx.commit()
        })
        .await
    }

    pub async fn list_threads(
        &self,
        collection_id: Option<&str>,
        limit: u32,
    ) -> AppResult<Vec<ThreadSummary>> {
        let cid = collection_id.map(str::to_owned);
        self.run(move |c| {
            c.prepare(&format!("{SUMMARY} WHERE ?1 IS NULL OR t.collection_id = ?1 ORDER BY t.created_at DESC, t.id DESC LIMIT ?2"))?
                .query_map(params![cid, limit as i64], summary)?
                .collect()
        })
        .await
    }

    pub async fn thread_summary(&self, id: &str) -> AppResult<ThreadSummary> {
        let id = s(id);
        self.run(move |c| {
            c.query_row(&format!("{SUMMARY} WHERE t.id = ?"), params![id], summary)
                .optional()
        })
        .await?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "thread"))
    }

    pub async fn thread_messages(&self, thread_id: &str) -> AppResult<Vec<MessageRow>> {
        let t = s(thread_id);
        self.run(move |c| {
            c.prepare("SELECT id, role, content, status, created_at FROM message WHERE thread_id = ? ORDER BY created_at, rowid")?
                .query_map(params![t], |r| {
                    Ok(MessageRow {
                        id: r.get("id")?,
                        role: r.get("role")?,
                        content: r.get("content")?,
                        status: r.get("status")?,
                        created_at: r.get("created_at")?,
                    })
                })?
                .collect()
        })
        .await
    }

    /// The question an answer replies to: the user message just before it in the same thread. `None` when the
    /// message does not exist.
    pub async fn message_question(&self, message_id: &str) -> AppResult<Option<String>> {
        let m = s(message_id);
        self.run(move |c| {
            c.query_row(
                "SELECT (SELECT u.content FROM message u
                          WHERE u.thread_id = a.thread_id AND u.role = 'user'
                            AND (u.created_at < a.created_at OR (u.created_at = a.created_at AND u.rowid < a.rowid))
                          ORDER BY u.created_at DESC, u.rowid DESC LIMIT 1)
                 FROM message a WHERE a.id = ?",
                params![m],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()
        })
        .await
        .map(|o| o.map(|q| q.unwrap_or_default()))
    }

    pub async fn message_citations(&self, message_id: &str) -> AppResult<Vec<CitationRow>> {
        let m = s(message_id);
        self.run(move |c| {
            c.prepare("SELECT n, passage_id, file_sha256, span_start, span_end, verified FROM citation WHERE message_id = ? ORDER BY n")?
                .query_map(params![m], |r| {
                    Ok(CitationRow {
                        n: r.get::<_, i64>("n")? as u32,
                        passage_id: r.get("passage_id")?,
                        file_sha256: r.get("file_sha256")?,
                        span_start: r.get::<_, i64>("span_start")? as u32,
                        span_end: r.get::<_, i64>("span_end")? as u32,
                        verified: r.get::<_, i64>("verified")? != 0,
                    })
                })?
                .collect()
        })
        .await
    }

    /// Full-text search over history (FR-HIS-02): threads with a matching message, newest first.
    pub async fn search_threads(&self, query: &str, limit: u32) -> AppResult<Vec<ThreadSummary>> {
        let Some(q) = crate::fts_query(query) else {
            return Ok(vec![]);
        };
        self.run(move |c| {
            c.prepare(&format!("{SUMMARY} WHERE t.id IN (
               SELECT m.thread_id FROM message_fts f JOIN message m ON m.rowid = f.rowid WHERE message_fts MATCH ?1)
             ORDER BY t.created_at DESC LIMIT ?2"))?
                .query_map(params![q, limit as i64], summary)?
                .collect()
        })
        .await
    }

    /// Every saved question and answer (messages and citations go with them).
    pub async fn delete_all_threads(&self) -> AppResult<()> {
        self.run(|c| c.execute("DELETE FROM thread", [])).await?;
        Ok(())
    }

    pub async fn delete_thread(&self, id: &str) -> AppResult<()> {
        let id = s(id);
        let n = self
            .run(move |c| c.execute("DELETE FROM thread WHERE id = ?", params![id]))
            .await?;
        if n == 0 {
            return Err(AppError::new(ErrorCode::NotFound, "thread"));
        }
        Ok(())
    }
}

fn summary(r: &rusqlite::Row) -> rusqlite::Result<ThreadSummary> {
    Ok(ThreadSummary {
        id: r.get("id")?,
        collection_id: r.get("collection_id")?,
        title: r.get("title")?,
        created_at: r.get("created_at")?,
        messages: r.get::<_, i64>("n")? as u32,
        citations: r.get::<_, i64>("cites")? as u32,
        not_found: r.get::<_, i64>("nf")? != 0,
    })
}
