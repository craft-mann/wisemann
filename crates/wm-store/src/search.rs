//! Passage vectors, keyword search and the joined view retrieval and answers need.

use rusqlite::{params, OptionalExtension};
use wm_types::AppResult;

use crate::Store;

/// A passage with where it came from: everything a citation card needs.
#[derive(Debug, Clone, PartialEq)]
pub struct PassageRef {
    pub id: String,
    pub file_id: String,
    pub path: String,
    pub file_sha256: String,
    pub page: Option<u32>,
    pub section: Option<String>,
    pub char_start: usize,
    pub char_end: usize,
    pub text: String,
}

fn to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}
fn from_blob(b: &[u8]) -> Vec<f32> {
    let (chunks, _) = b.as_chunks::<4>();
    chunks.iter().map(|c| f32::from_le_bytes(*c)).collect()
}

/// A safe FTS5 query from free text: every word quoted, joined with OR (a question is not a query language).
pub fn fts_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1)
        .map(|w| format!("\"{w}\""))
        .collect();
    (!words.is_empty()).then(|| words.join(" OR "))
}

impl Store {
    /// Passages with no vector for `model_id`, oldest first: the backfill queue.
    pub async fn passages_to_embed(
        &self,
        model_id: &str,
        limit: u32,
    ) -> AppResult<Vec<(String, String)>> {
        let m = model_id.to_owned();
        self.run(move |c| {
            c.prepare(
                "SELECT p.id, p.text FROM passage p
                 WHERE NOT EXISTS (SELECT 1 FROM passage_vec v WHERE v.passage_id = p.id AND v.model_id = ?1)
                 ORDER BY p.rowid LIMIT ?2",
            )?
            .query_map(params![m, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
        })
        .await
    }

    pub async fn put_vectors(&self, model_id: &str, items: &[(String, Vec<f32>)]) -> AppResult<()> {
        let (m, items) = (model_id.to_owned(), items.to_vec());
        self.run(move |c| {
            let tx = c.transaction()?;
            for (id, v) in &items {
                tx.execute(
                    "INSERT OR REPLACE INTO passage_vec (passage_id, model_id, dim, vec) VALUES (?, ?, ?, ?)",
                    params![id, m, v.len() as i64, to_blob(v)],
                )?;
            }
            tx.commit()
        })
        .await
    }

    /// All vectors of a collection for one model (passage id, vector).
    pub async fn vectors_of(
        &self,
        collection_id: &str,
        model_id: &str,
    ) -> AppResult<Vec<(String, Vec<f32>)>> {
        let (c_id, m) = (collection_id.to_owned(), model_id.to_owned());
        self.run(move |c| {
            c.prepare(
                "SELECT v.passage_id, v.vec FROM passage_vec v
                 JOIN passage p ON p.id = v.passage_id JOIN file f ON f.id = p.file_id JOIN source s ON s.id = f.source_id
                 WHERE s.collection_id = ?1 AND v.model_id = ?2 AND f.status = 'ok'",
            )?
            .query_map(params![c_id, m], |r| {
                Ok((r.get::<_, String>(0)?, from_blob(&r.get::<_, Vec<u8>>(1)?)))
            })?
            .collect()
        })
        .await
    }

    /// BM25 keyword matches inside one collection, best first (passage id, score where bigger is better).
    pub async fn keyword_search(
        &self,
        collection_id: &str,
        question: &str,
        limit: u32,
    ) -> AppResult<Vec<(String, f64)>> {
        let Some(q) = fts_query(question) else {
            return Ok(vec![]);
        };
        let c_id = collection_id.to_owned();
        self.run(move |c| {
            c.prepare(
                "SELECT p.id, -bm25(passage_fts) AS score FROM passage_fts
                 JOIN passage p ON p.rowid = passage_fts.rowid JOIN file f ON f.id = p.file_id JOIN source s ON s.id = f.source_id
                 WHERE passage_fts MATCH ?1 AND s.collection_id = ?2 AND f.status = 'ok'
                 ORDER BY score DESC LIMIT ?3",
            )?
            .query_map(params![q, c_id, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
        })
        .await
    }

    pub async fn passage_refs(&self, ids: &[String]) -> AppResult<Vec<PassageRef>> {
        let ids = ids.to_vec();
        self.run(move |c| {
            let mut stmt = c.prepare(
                "SELECT p.id, p.file_id, f.path, f.sha256, p.page, p.section, p.char_start, p.char_end, p.text
                 FROM passage p JOIN file f ON f.id = p.file_id WHERE p.id = ?",
            )?;
            let mut out = Vec::with_capacity(ids.len());
            for id in &ids {
                let r = stmt
                    .query_row(params![id], |r| {
                        Ok(PassageRef {
                            id: r.get("id")?,
                            file_id: r.get("file_id")?,
                            path: r.get("path")?,
                            file_sha256: r.get("sha256")?,
                            page: r.get::<_, Option<i64>>("page")?.map(|p| p as u32),
                            section: r.get("section")?,
                            char_start: r.get::<_, i64>("char_start")? as usize,
                            char_end: r.get::<_, i64>("char_end")? as usize,
                            text: r.get("text")?,
                        })
                    })
                    .optional()?;
                out.extend(r);
            }
            Ok(out)
        })
        .await
    }

    pub async fn vector_count(&self, model_id: &str) -> AppResult<i64> {
        let m = model_id.to_owned();
        self.run(move |c| {
            c.query_row(
                "SELECT COUNT(*) FROM passage_vec WHERE model_id = ?",
                params![m],
                |r| r.get(0),
            )
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_text_becomes_a_safe_query() {
        assert_eq!(
            fts_query("What's the \"notice\" period? (OR NOT *)").as_deref(),
            Some("\"What\" OR \"the\" OR \"notice\" OR \"period\" OR \"OR\" OR \"NOT\"")
        );
        assert_eq!(fts_query("? ! a"), None);
    }

    #[test]
    fn vectors_round_trip() {
        let v = vec![0.5f32, -1.25, 3.0];
        assert_eq!(from_blob(&to_blob(&v)), v);
    }
}
