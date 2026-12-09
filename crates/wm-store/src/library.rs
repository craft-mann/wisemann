//! Collections, sources, files and passages (FR-COL-01..07).

use std::collections::HashMap;

use rusqlite::{params, OptionalExtension};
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
    /// Recognised from a scan (FR-COL-08).
    pub recognised: bool,
}

fn not_found(what: &str) -> AppError {
    AppError::new(ErrorCode::NotFound, what)
}

fn source_from(r: &rusqlite::Row) -> rusqlite::Result<Source> {
    Ok(Source {
        id: r.get("id")?,
        collection_id: r.get("collection_id")?,
        path: r.get("path")?,
        kind: r.get("kind")?,
        recursive: r.get::<_, i64>("recursive")? != 0,
        watching: r.get::<_, i64>("watching")? != 0,
    })
}

fn file_row(r: &rusqlite::Row) -> rusqlite::Result<FileRow> {
    Ok(FileRow {
        id: r.get("id")?,
        path: r.get("path")?,
        size: r.get("size")?,
        mtime: r.get("mtime")?,
        sha256: r.get("sha256")?,
        status: r.get("status")?,
    })
}

fn o(v: Option<&str>) -> Option<String> {
    v.map(str::to_owned)
}

impl Store {
    // ---- collections ----

    pub async fn create_collection(&self, name: &str, embed_model: &str) -> AppResult<Collection> {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Err(AppError::new(ErrorCode::InvalidInput, "name is empty"));
        }
        let (id, t, em, n2) = (new_id(), now(), embed_model.to_owned(), name.clone());
        let id2 = id.clone();
        let taken = self
            .run(move |c| {
                let taken: i64 = c.query_row(
                    "SELECT COUNT(*) FROM collection WHERE name = ? COLLATE NOCASE",
                    params![n2],
                    |r| r.get(0),
                )?;
                if taken == 0 {
                    c.execute("INSERT INTO collection (id, name, created_at, updated_at, strict_citations, embed_model_id) VALUES (?, ?, ?, ?, 1, ?)",
                        params![id2, n2, t, t, em])?;
                }
                Ok(taken)
            })
            .await?;
        if taken > 0 {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                format!("a collection named {name:?} exists"),
            ));
        }
        self.collection(&id).await
    }

    /// By id, or by exact name (case-insensitive) so the CLI can say `wisemann source add Work ~/docs`.
    pub async fn resolve_collection(&self, id_or_name: &str) -> AppResult<String> {
        let k = id_or_name.to_owned();
        self.run(move |c| {
            c.query_row(
                "SELECT id FROM collection WHERE id = ?1 OR name = ?1 COLLATE NOCASE ORDER BY id = ?1 DESC LIMIT 1",
                params![k],
                |r| r.get::<_, String>(0),
            )
            .optional()
        })
        .await?
        .ok_or_else(|| not_found("collection"))
    }

    /// Switch "answer only with citations" for one collection (FR-ASK-04).
    pub async fn set_strict_citations(&self, id: &str, strict: bool) -> AppResult<()> {
        let id = id.to_owned();
        let n = self
            .run(move |c| {
                c.execute(
                    "UPDATE collection SET strict_citations = ?, updated_at = ? WHERE id = ?",
                    params![strict as i64, now(), id],
                )
            })
            .await?;
        if n == 0 {
            return Err(not_found("collection"));
        }
        Ok(())
    }

    pub async fn rename_collection(&self, id: &str, name: &str) -> AppResult<()> {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Err(AppError::new(ErrorCode::InvalidInput, "name is empty"));
        }
        let id = id.to_owned();
        let n = self
            .run(move |c| {
                c.execute(
                    "UPDATE collection SET name = ?, updated_at = ? WHERE id = ?",
                    params![name, now(), id],
                )
            })
            .await?;
        if n == 0 {
            return Err(not_found("collection"));
        }
        Ok(())
    }

    /// Removes the index and history for the collection (cascade). Never touches the user's files.
    pub async fn delete_collection(&self, id: &str) -> AppResult<()> {
        let id = id.to_owned();
        let n = self
            .run(move |c| c.execute("DELETE FROM collection WHERE id = ?", params![id]))
            .await?;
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
        let rows: Vec<(String, String, i64, i64, bool)> = self
            .run(|c| {
                c.prepare("SELECT id, name, created_at, updated_at, strict_citations FROM collection ORDER BY created_at, id")?
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, i64>(4)? != 0)))?
                    .collect()
            })
            .await?;
        let mut stats = self.stats_by_collection().await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, name, created_at, updated_at, strict_citations)| Collection {
                    stats: stats.remove(&id).unwrap_or_default(),
                    id,
                    name,
                    created_at,
                    updated_at,
                    strict_citations,
                },
            )
            .collect())
    }

    async fn stats_by_collection(&self) -> AppResult<HashMap<String, CollectionStats>> {
        self.run(|c| {
            let mut out: HashMap<String, CollectionStats> = HashMap::new();
            for r in c
                .prepare("SELECT collection_id, COUNT(*) n FROM source GROUP BY collection_id")?
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            {
                let (id, n) = r?;
                out.entry(id).or_default().sources = n as u32;
            }
            // One row per file keeps the extension logic in Rust, which is simpler than SQL string slicing.
            let files: Vec<(String, String, String, Option<i64>)> = c
                .prepare("SELECT s.collection_id, f.status, f.path, f.indexed_at FROM file f JOIN source s ON s.id = f.source_id")?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<Result<_, _>>()?;
            for (cid, st, p, last) in files {
                let s = out.entry(cid).or_default();
                s.files += 1;
                match st.as_str() {
                    "queued" | "indexing" => s.pending += 1,
                    "needs_ocr" => s.needs_ocr += 1,
                    "failed" => s.failed += 1,
                    "unsupported" => s.unsupported += 1,
                    _ => {}
                }
                if let Some(ext) = std::path::Path::new(&p).extension().and_then(|e| e.to_str()) {
                    *s.types.entry(ext.to_ascii_lowercase()).or_insert(0) += 1;
                }
                s.last_indexed = s.last_indexed.max(last);
            }
            for r in c
                .prepare("SELECT s.collection_id, COUNT(*) FROM passage p JOIN file f ON f.id = p.file_id JOIN source s ON s.id = f.source_id GROUP BY s.collection_id")?
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            {
                let (id, n) = r?;
                out.entry(id).or_default().passages = n as u32;
            }
            Ok(out)
        })
        .await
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
        let (id2, cid, path, kind) = (
            id.clone(),
            collection_id.to_owned(),
            path.to_owned(),
            kind.to_owned(),
        );
        let r = self
            .run_raw(move |c| {
                c.execute(
                    "INSERT INTO source (id, collection_id, path, kind, recursive, watching) VALUES (?, ?, ?, ?, ?, 1)",
                    params![id2, cid, path, kind, recursive as i64],
                )
            })
            .await?;
        match r {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
            {
                return Err(AppError::new(
                    ErrorCode::InvalidInput,
                    "already in this collection",
                ));
            }
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY =>
            {
                return Err(not_found("collection"));
            }
            Err(e) => return Err(internal(e)),
        }
        self.source(&id).await
    }

    pub async fn source(&self, id: &str) -> AppResult<Source> {
        let id = id.to_owned();
        self.run(move |c| {
            c.query_row(
                "SELECT * FROM source WHERE id = ?",
                params![id],
                source_from,
            )
            .optional()
        })
        .await?
        .ok_or_else(|| not_found("source"))
    }

    pub async fn list_sources(&self, collection_id: Option<&str>) -> AppResult<Vec<Source>> {
        let cid = o(collection_id);
        self.run(move |c| {
            c.prepare("SELECT * FROM source WHERE ?1 IS NULL OR collection_id = ?1 ORDER BY rowid")?
                .query_map(params![cid], source_from)?
                .collect()
        })
        .await
    }

    /// Drops the source and the index of its files; the files themselves are never touched.
    pub async fn remove_source(&self, id: &str) -> AppResult<()> {
        let id = id.to_owned();
        let n = self
            .run(move |c| c.execute("DELETE FROM source WHERE id = ?", params![id]))
            .await?;
        if n == 0 {
            return Err(not_found("source"));
        }
        Ok(())
    }

    // ---- files and passages ----

    pub async fn file_rows(&self, source_id: &str) -> AppResult<Vec<FileRow>> {
        let sid = source_id.to_owned();
        self.run(move |c| {
            c.prepare("SELECT id, path, size, mtime, sha256, status FROM file WHERE source_id = ?")?
                .query_map(params![sid], file_row)?
                .collect()
        })
        .await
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
        let (id, sid, path, mime, status, ec) = (
            new_id(),
            source_id.to_owned(),
            path.to_owned(),
            mime.to_owned(),
            status.to_owned(),
            o(error_code),
        );
        self.run(move |c| {
            c.execute(
                "INSERT INTO file (id, source_id, path, mime, size, mtime, sha256, status, error_code)
                 VALUES (?, ?, ?, ?, ?, ?, '', ?, ?)
                 ON CONFLICT(path) DO UPDATE SET source_id = excluded.source_id, mime = excluded.mime,
                   size = excluded.size, mtime = excluded.mtime, status = excluded.status, error_code = excluded.error_code",
                params![id, sid, path, mime, size, mtime, status, ec],
            )?;
            c.query_row("SELECT id FROM file WHERE path = ?", params![path], |r| r.get(0))
        })
        .await
    }

    pub async fn set_file_status(
        &self,
        id: &str,
        status: &str,
        error_code: Option<&str>,
    ) -> AppResult<()> {
        let (id, status, ec) = (id.to_owned(), status.to_owned(), o(error_code));
        self.run(move |c| {
            c.execute(
                "UPDATE file SET status = ?, error_code = ? WHERE id = ?",
                params![status, ec, id],
            )
        })
        .await?;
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
        let id = id.to_owned();
        self.run(move |c| c.execute("DELETE FROM file WHERE id = ?", params![id]))
            .await?;
        Ok(())
    }

    pub async fn passage_count(&self, file_id: &str) -> AppResult<i64> {
        let id = file_id.to_owned();
        self.run(move |c| {
            c.query_row(
                "SELECT COUNT(*) FROM passage WHERE file_id = ?",
                params![id],
                |r| r.get(0),
            )
        })
        .await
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
        let (id, sha, status, ec, passages) = (
            id.to_owned(),
            sha256.to_owned(),
            status.to_owned(),
            o(error_code),
            passages.to_vec(),
        );
        self.run(move |c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM passage WHERE file_id = ?", params![id])?;
            {
                let mut ins = tx.prepare("INSERT INTO passage (id, file_id, ordinal, page, section, char_start, char_end, token_count, text, recognised) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")?;
                for (i, p) in passages.iter().enumerate() {
                    ins.execute(params![
                        new_id(),
                        id,
                        i as i64,
                        p.page.map(i64::from),
                        p.section,
                        p.char_start as i64,
                        p.char_end as i64,
                        p.token_count as i64,
                        p.text,
                        p.recognised as i64
                    ])?;
                }
            }
            tx.execute(
                "UPDATE file SET sha256 = ?, status = ?, error_code = ?, pages = ?, indexed_at = ? WHERE id = ?",
                params![sha, status, ec, pages.map(i64::from), now(), id],
            )?;
            tx.execute(
                "UPDATE collection SET updated_at = ? WHERE id = (SELECT collection_id FROM source WHERE id = (SELECT source_id FROM file WHERE id = ?))",
                params![now(), id],
            )?;
            tx.commit()
        })
        .await
    }

    pub async fn list_files(
        &self,
        collection_id: &str,
        status: Option<&str>,
    ) -> AppResult<Vec<FileInfo>> {
        let (cid, status) = (collection_id.to_owned(), o(status));
        self.run(move |c| {
            c.prepare(
                "SELECT f.*, (SELECT COUNT(*) FROM passage p WHERE p.file_id = f.id) AS passages
                 FROM file f JOIN source s ON s.id = f.source_id
                 WHERE s.collection_id = ?1 AND (?2 IS NULL OR f.status = ?2) ORDER BY f.path",
            )?
            .query_map(params![cid, status], |r| {
                Ok(FileInfo {
                    id: r.get("id")?,
                    source_id: r.get("source_id")?,
                    path: r.get("path")?,
                    mime: r.get("mime")?,
                    size: r.get("size")?,
                    status: r.get("status")?,
                    error_code: r.get("error_code")?,
                    pages: r.get("pages")?,
                    passages: r.get("passages")?,
                    indexed_at: r.get("indexed_at")?,
                })
            })?
            .collect()
        })
        .await
    }

    /// Passage texts of a file in order, with locations (used by tests now, by retrieval in M4).
    /// Whether `path` is a file some collection has indexed (the app only opens files it knows about).
    pub async fn file_known(&self, path: &str) -> AppResult<bool> {
        let path = path.to_owned();
        self.run(move |c| {
            c.query_row(
                "SELECT COUNT(*) FROM file WHERE path = ?",
                params![path],
                |r| r.get::<_, i64>(0),
            )
        })
        .await
        .map(|n| n > 0)
    }

    /// How many pages the file has, when the parser knew.
    pub async fn file_pages(&self, file_id: &str) -> AppResult<Option<i64>> {
        let id = file_id.to_owned();
        self.run(move |c| {
            c.query_row("SELECT pages FROM file WHERE id = ?", params![id], |r| {
                r.get(0)
            })
        })
        .await
    }

    pub async fn passages_of(
        &self,
        file_id: &str,
    ) -> AppResult<Vec<(Option<i64>, Option<String>, String)>> {
        let id = file_id.to_owned();
        self.run(move |c| {
            c.prepare("SELECT page, section, text FROM passage WHERE file_id = ? ORDER BY ordinal")?
                .query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect()
        })
        .await
    }

    /// The ids of a file's passages, in reading order.
    pub async fn passage_ids_of(&self, file_id: &str) -> AppResult<Vec<String>> {
        let id = file_id.to_owned();
        self.run(move |c| {
            c.prepare("SELECT id FROM passage WHERE file_id = ? ORDER BY ordinal")?
                .query_map(params![id], |r| r.get(0))?
                .collect()
        })
        .await
    }
}
