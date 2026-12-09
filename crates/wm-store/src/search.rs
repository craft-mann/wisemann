//! Passage vectors, keyword search and the joined view retrieval and answers need.

use rusqlite::types::Value;
use rusqlite::{params, OptionalExtension};
use wm_types::{AppResult, AskFilter};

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
    /// The text came from text recognition (a scan), so it may contain mistakes (FR-COL-08).
    pub recognised: bool,
}

/// A passage waiting for its vector.
#[derive(Debug, Clone)]
pub struct ToEmbed {
    pub passage_id: String,
    pub collection_id: String,
    pub text: String,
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
    pub async fn passages_to_embed(&self, model_id: &str, limit: u32) -> AppResult<Vec<ToEmbed>> {
        let m = model_id.to_owned();
        self.run(move |c| {
            c.prepare(
                "SELECT p.id, s.collection_id, p.text FROM passage p
                 JOIN file f ON f.id = p.file_id JOIN source s ON s.id = f.source_id
                 WHERE NOT EXISTS (SELECT 1 FROM passage_vec v WHERE v.passage_id = p.id AND v.model_id = ?1)
                 ORDER BY p.rowid LIMIT ?2",
            )?
            .query_map(params![m, limit as i64], |r| {
                Ok(ToEmbed {
                    passage_id: r.get(0)?,
                    collection_id: r.get(1)?,
                    text: r.get(2)?,
                })
            })?
            .collect()
        })
        .await
    }

    /// Record that these passages now have a vector in the index (`(passage id, vector size)`).
    pub async fn mark_embedded(&self, model_id: &str, items: &[(String, usize)]) -> AppResult<()> {
        let (m, items) = (model_id.to_owned(), items.to_vec());
        self.run(move |c| {
            let tx = c.transaction()?;
            for (id, dim) in &items {
                tx.execute(
                    "INSERT OR REPLACE INTO passage_vec (passage_id, model_id, dim) VALUES (?, ?, ?)",
                    params![id, m, *dim as i64],
                )?;
            }
            tx.commit()
        })
        .await
    }

    /// Passage ids recorded as embedded with `model_id` (to find index entries whose passage is gone).
    pub async fn embedded_ids(
        &self,
        model_id: &str,
    ) -> AppResult<std::collections::HashSet<String>> {
        let m = model_id.to_owned();
        self.run(move |c| {
            c.prepare("SELECT passage_id FROM passage_vec WHERE model_id = ?")?
                .query_map(params![m], |r| r.get(0))?
                .collect()
        })
        .await
    }

    /// Of these passage ids, those that exist and belong to a file that indexed fine.
    pub async fn live_passages(
        &self,
        ids: &[String],
    ) -> AppResult<std::collections::HashSet<String>> {
        self.live_passages_matching(ids, &AskFilter::default())
            .await
    }

    /// The passages among `ids` that still exist, are readable, and pass `filter`.
    pub async fn live_passages_matching(
        &self,
        ids: &[String],
        filter: &AskFilter,
    ) -> AppResult<std::collections::HashSet<String>> {
        let ids = ids.to_vec();
        let (clause, vals) = filter_clause(filter);
        self.run(move |c| {
            let mut stmt = c.prepare(&format!(
                "SELECT 1 FROM passage p JOIN file f ON f.id = p.file_id WHERE p.id = ? AND f.status = 'ok'{clause}"
            ))?;
            let mut out = std::collections::HashSet::new();
            for id in &ids {
                let args = std::iter::once(Value::Text(id.clone())).chain(vals.iter().cloned());
                if stmt.exists(rusqlite::params_from_iter(args))? {
                    out.insert(id.clone());
                }
            }
            Ok(out)
        })
        .await
    }

    /// BM25 keyword matches inside one collection, best first (passage id, score where bigger is better).
    pub async fn keyword_search(
        &self,
        collection_id: &str,
        question: &str,
        limit: u32,
        filter: &AskFilter,
    ) -> AppResult<Vec<(String, f64)>> {
        let Some(q) = fts_query(question) else {
            return Ok(vec![]);
        };
        let c_id = collection_id.to_owned();
        let (clause, vals) = filter_clause(filter);
        self.run(move |c| {
            let args = [Value::Text(q), Value::Text(c_id)]
                .into_iter()
                .chain(vals)
                .chain(std::iter::once(Value::Integer(i64::from(limit))));
            c.prepare(&format!(
                "SELECT p.id, -bm25(passage_fts) AS score FROM passage_fts
                 JOIN passage p ON p.rowid = passage_fts.rowid JOIN file f ON f.id = p.file_id JOIN source s ON s.id = f.source_id
                 WHERE passage_fts MATCH ? AND s.collection_id = ? AND f.status = 'ok'{clause}
                 ORDER BY score DESC LIMIT ?"
            ))?
            .query_map(rusqlite::params_from_iter(args), |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
        })
        .await
    }

    pub async fn passage_refs(&self, ids: &[String]) -> AppResult<Vec<PassageRef>> {
        let ids = ids.to_vec();
        self.run(move |c| {
            let mut stmt = c.prepare(
                "SELECT p.id, p.file_id, f.path, f.sha256, p.page, p.section, p.char_start, p.char_end, p.text, p.recognised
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
                            recognised: r.get::<_, i64>("recognised")? != 0,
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

/// The extra `AND ...` conditions (and their values) that restrict files to those matching `filter`. The file
/// table is aliased `f` in every query that uses it.
fn filter_clause(filter: &AskFilter) -> (String, Vec<Value>) {
    let mut sql = String::new();
    let mut vals: Vec<Value> = vec![];
    if !filter.types.is_empty() {
        let conds = vec!["lower(f.path) LIKE ?"; filter.types.len()].join(" OR ");
        sql.push_str(&format!(" AND ({conds})"));
        for t in &filter.types {
            vals.push(Value::Text(format!(
                "%.{}",
                t.trim().trim_start_matches('.').to_lowercase()
            )));
        }
    }
    if let Some(a) = filter.modified_after {
        sql.push_str(" AND f.mtime >= ?");
        vals.push(Value::Integer(a));
    }
    if let Some(b) = filter.modified_before {
        sql.push_str(" AND f.mtime <= ?");
        vals.push(Value::Integer(b));
    }
    (sql, vals)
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
}
