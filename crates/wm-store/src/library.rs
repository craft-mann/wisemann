//! Collections, sources, files and passages (FR-COL-01..07).

use std::collections::HashMap;

use sqlx::Row;
use wm_types::{AppError, AppResult, Collection, CollectionStats, ErrorCode, FileInfo, Source};

use crate::{internal, new_id, now, Store};

/// What the indexer needs to know about a file it has seen before.
#[derive(Debug, Clone)]
pub struct FileRow {
    pub id: String,
    pub path: String,
    pub size: i64,
    pub mtime: i64,
    pub sha256: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct NewPassage {
    pub text: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub char_start: usize,
    pub char_end: usize,
    pub token_count: usize,
}

fn not_found(what: &str) -> AppError {
    AppError::new(ErrorCode::NotFound, what)
}

fn source_from(r: &sqlx::sqlite::SqliteRow) -> Source {
    Source {
        id: r.get("id"),
        collection_id: r.get("collection_id"),
        path: r.get("path"),
        kind: r.get("kind"),
        recursive: r.get::<i64, _>("recursive") != 0,
        watching: r.get::<i64, _>("watching") != 0,
    }
}

impl Store {
    // ---- collections ----

    pub async fn create_collection(&self, name: &str, embed_model: &str) -> AppResult<Collection> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::new(ErrorCode::InvalidInput, "name is empty"));
        }
        let taken: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM collection WHERE name = ? COLLATE NOCASE")
                .bind(name)
                .fetch_one(&self.pool)
                .await
                .map_err(internal)?;
        if taken.0 > 0 {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!("a collection named {name:?} exists"),
            ));
        }
        let (id, t) = (new_id(), now());
        sqlx::query("INSERT INTO collection (id, name, created_at, updated_at, strict_citations, embed_model_id) VALUES (?, ?, ?, ?, 1, ?)")
            .bind(&id)
            .bind(name)
            .bind(t)
            .bind(t)
            .bind(embed_model)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        self.collection(&id).await
    }

    /// By id, or by exact name (case-insensitive) so the CLI can say `wisemann source add Work ~/docs`.
    pub async fn resolve_collection(&self, id_or_name: &str) -> AppResult<String> {
        let r: Option<(String,)> =
            sqlx::query_as("SELECT id FROM collection WHERE id = ? OR name = ? COLLATE NOCASE ORDER BY id = ? DESC LIMIT 1")
                .bind(id_or_name)
                .bind(id_or_name)
                .bind(id_or_name)
                .fetch_optional(&self.pool)
                .await
                .map_err(internal)?;
        r.map(|r| r.0).ok_or_else(|| not_found("collection"))
    }

    pub async fn rename_collection(&self, id: &str, name: &str) -> AppResult<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::new(ErrorCode::InvalidInput, "name is empty"));
        }
        let n = sqlx::query("UPDATE collection SET name = ?, updated_at = ? WHERE id = ?")
            .bind(name)
            .bind(now())
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?
            .rows_affected();
        if n == 0 {
            return Err(not_found("collection"));
        }
        Ok(())
    }

    /// Removes the index and history for the collection (cascade). Never touches the user's files.
    pub async fn delete_collection(&self, id: &str) -> AppResult<()> {
        let n = sqlx::query("DELETE FROM collection WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?
            .rows_affected();
        if n == 0 {
            return Err(not_found("collection"));
        }
        Ok(())
    }

    pub async fn collection(&self, id: &str) -> AppResult<Collection> {
        let all = self.list_collections().await?;
        all.into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| not_found("collection"))
    }

    pub async fn list_collections(&self) -> AppResult<Vec<Collection>> {
        let rows = sqlx::query("SELECT id, name, created_at, updated_at, strict_citations FROM collection ORDER BY created_at, id")
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        let mut stats = self.stats_by_collection().await?;
        Ok(rows
            .iter()
            .map(|r| {
                let id: String = r.get("id");
                Collection {
                    stats: stats.remove(&id).unwrap_or_default(),
                    id,
                    name: r.get("name"),
                    created_at: r.get("created_at"),
                    updated_at: r.get("updated_at"),
                    strict_citations: r.get::<i64, _>("strict_citations") != 0,
                }
            })
            .collect())
    }

    async fn stats_by_collection(&self) -> AppResult<HashMap<String, CollectionStats>> {
        let mut out: HashMap<String, CollectionStats> = HashMap::new();
        for r in sqlx::query("SELECT collection_id, COUNT(*) n FROM source GROUP BY collection_id")
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?
        {
            out.entry(r.get("collection_id")).or_default().sources = r.get::<i64, _>("n") as u32;
        }
        // One row per file keeps the extension logic in Rust, which is simpler than SQL string slicing.
        let files = sqlx::query(
            "SELECT s.collection_id c, f.status st, f.path p, f.indexed_at last
             FROM file f JOIN source s ON s.id = f.source_id",
        );
        for r in files.fetch_all(&self.pool).await.map_err(internal)? {
            let c: String = r.get("c");
            let s = out.entry(c).or_default();
            s.files += 1;
            match r.get::<String, _>("st").as_str() {
                "queued" | "indexing" => s.pending += 1,
                "needs_ocr" => s.needs_ocr += 1,
                "failed" => s.failed += 1,
                "unsupported" => s.unsupported += 1,
                _ => {}
            }
            let p: String = r.get("p");
            if let Some(ext) = std::path::Path::new(&p)
                .extension()
                .and_then(|e| e.to_str())
            {
                *s.types.entry(ext.to_ascii_lowercase()).or_insert(0) += 1;
            }
            let last: Option<i64> = r.get("last");
            s.last_indexed = s.last_indexed.max(last);
        }
        for r in sqlx::query(
            "SELECT s.collection_id c, COUNT(*) n FROM passage p JOIN file f ON f.id = p.file_id JOIN source s ON s.id = f.source_id GROUP BY s.collection_id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?
        {
            out.entry(r.get("c")).or_default().passages = r.get::<i64, _>("n") as u32;
        }
        Ok(out)
    }

    // ---- sources ----

    pub async fn add_source(
        &self,
        collection_id: &str,
        path: &str,
        kind: &str,
        recursive: bool,
    ) -> AppResult<Source> {
        let id = new_id();
        let r = sqlx::query("INSERT INTO source (id, collection_id, path, kind, recursive, watching) VALUES (?, ?, ?, ?, ?, 1)")
            .bind(&id)
            .bind(collection_id)
            .bind(path)
            .bind(kind)
            .bind(recursive as i64)
            .execute(&self.pool)
            .await;
        match r {
            Ok(_) => {}
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    "already in this collection",
                ));
            }
            Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => {
                return Err(not_found("collection"));
            }
            Err(e) => return Err(internal(e)),
        }
        self.source(&id).await
    }

    pub async fn source(&self, id: &str) -> AppResult<Source> {
        sqlx::query("SELECT * FROM source WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(internal)?
            .map(|r| source_from(&r))
            .ok_or_else(|| not_found("source"))
    }

    pub async fn list_sources(&self, collection_id: Option<&str>) -> AppResult<Vec<Source>> {
        let rows = sqlx::query(
            "SELECT * FROM source WHERE ?1 IS NULL OR collection_id = ?1 ORDER BY rowid",
        )
        .bind(collection_id)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows.iter().map(source_from).collect())
    }

    /// Drops the source and the index of its files; the files themselves are never touched.
    pub async fn remove_source(&self, id: &str) -> AppResult<()> {
        let n = sqlx::query("DELETE FROM source WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?
            .rows_affected();
        if n == 0 {
            return Err(not_found("source"));
        }
        Ok(())
    }

    // ---- files and passages ----

    pub async fn file_rows(&self, source_id: &str) -> AppResult<Vec<FileRow>> {
        let rows = sqlx::query(
            "SELECT id, path, size, mtime, sha256, status FROM file WHERE source_id = ?",
        )
        .bind(source_id)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| FileRow {
                id: r.get("id"),
                path: r.get("path"),
                size: r.get("size"),
                mtime: r.get("mtime"),
                sha256: r.get("sha256"),
                status: r.get("status"),
            })
            .collect())
    }

    /// Insert a file as `queued` (or reset an existing one to queued with its new size and mtime).
    #[allow(clippy::too_many_arguments)]
    pub async fn queue_file(
        &self,
        source_id: &str,
        path: &str,
        mime: &str,
        size: i64,
        mtime: i64,
        status: &str,
        error_code: Option<&str>,
    ) -> AppResult<String> {
        let id = new_id();
        sqlx::query(
            "INSERT INTO file (id, source_id, path, mime, size, mtime, sha256, status, error_code)
             VALUES (?, ?, ?, ?, ?, ?, '', ?, ?)
             ON CONFLICT(path) DO UPDATE SET source_id = excluded.source_id, mime = excluded.mime,
               size = excluded.size, mtime = excluded.mtime, status = excluded.status, error_code = excluded.error_code",
        )
        .bind(&id)
        .bind(source_id)
        .bind(path)
        .bind(mime)
        .bind(size)
        .bind(mtime)
        .bind(status)
        .bind(error_code)
        .execute(&self.pool)
        .await
        .map_err(internal)?;
        let r: (String,) = sqlx::query_as("SELECT id FROM file WHERE path = ?")
            .bind(path)
            .fetch_one(&self.pool)
            .await
            .map_err(internal)?;
        Ok(r.0)
    }

    pub async fn set_file_status(
        &self,
        id: &str,
        status: &str,
        error_code: Option<&str>,
    ) -> AppResult<()> {
        sqlx::query("UPDATE file SET status = ?, error_code = ? WHERE id = ?")
            .bind(status)
            .bind(error_code)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }

    pub async fn queued_files(&self, source_id: &str) -> AppResult<Vec<FileRow>> {
        Ok(self
            .file_rows(source_id)
            .await?
            .into_iter()
            .filter(|f| f.status == "queued" || f.status == "indexing")
            .collect())
    }

    pub async fn delete_file(&self, id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM file WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }

    pub async fn passage_count(&self, file_id: &str) -> AppResult<i64> {
        let r: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM passage WHERE file_id = ?")
            .bind(file_id)
            .fetch_one(&self.pool)
            .await
            .map_err(internal)?;
        Ok(r.0)
    }

    /// Commit one file's result in a single transaction: old passages out, new passages in, status set.
    /// A crash before the commit leaves the previous committed index untouched (NFR-REL-02).
    #[allow(clippy::too_many_arguments)]
    pub async fn commit_file(
        &self,
        id: &str,
        sha256: &str,
        status: &str,
        error_code: Option<&str>,
        pages: Option<u32>,
        passages: &[NewPassage],
    ) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        sqlx::query("DELETE FROM passage WHERE file_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        for (i, p) in passages.iter().enumerate() {
            sqlx::query("INSERT INTO passage (id, file_id, ordinal, page, section, char_start, char_end, token_count, text) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
                .bind(new_id())
                .bind(id)
                .bind(i as i64)
                .bind(p.page.map(i64::from))
                .bind(&p.section)
                .bind(p.char_start as i64)
                .bind(p.char_end as i64)
                .bind(p.token_count as i64)
                .bind(&p.text)
                .execute(&mut *tx)
                .await
                .map_err(internal)?;
        }
        sqlx::query("UPDATE file SET sha256 = ?, status = ?, error_code = ?, pages = ?, indexed_at = ? WHERE id = ?")
            .bind(sha256)
            .bind(status)
            .bind(error_code)
            .bind(pages.map(i64::from))
            .bind(now())
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        sqlx::query("UPDATE collection SET updated_at = ? WHERE id = (SELECT collection_id FROM source WHERE id = (SELECT source_id FROM file WHERE id = ?))")
            .bind(now())
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        tx.commit().await.map_err(internal)
    }

    pub async fn list_files(
        &self,
        collection_id: &str,
        status: Option<&str>,
    ) -> AppResult<Vec<FileInfo>> {
        let rows = sqlx::query(
            "SELECT f.*, (SELECT COUNT(*) FROM passage p WHERE p.file_id = f.id) AS passages
             FROM file f JOIN source s ON s.id = f.source_id
             WHERE s.collection_id = ?1 AND (?2 IS NULL OR f.status = ?2) ORDER BY f.path",
        )
        .bind(collection_id)
        .bind(status)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| FileInfo {
                id: r.get("id"),
                source_id: r.get("source_id"),
                path: r.get("path"),
                mime: r.get("mime"),
                size: r.get("size"),
                status: r.get("status"),
                error_code: r.get("error_code"),
                pages: r.get("pages"),
                passages: r.get("passages"),
                indexed_at: r.get("indexed_at"),
            })
            .collect())
    }

    /// Passage texts of a file in order, with locations (used by tests now, by retrieval in M4).
    pub async fn passages_of(
        &self,
        file_id: &str,
    ) -> AppResult<Vec<(Option<i64>, Option<String>, String)>> {
        let rows = sqlx::query(
            "SELECT page, section, text FROM passage WHERE file_id = ? ORDER BY ordinal",
        )
        .bind(file_id)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| (r.get("page"), r.get("section"), r.get("text")))
            .collect())
    }
}
