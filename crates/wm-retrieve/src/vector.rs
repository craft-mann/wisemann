//! The vector index: one LanceDB table per embedding model (vectors from different models can't be
//! compared). SQLite stays the source of truth for passages; this index only answers "which passages are
//! nearest", and anything it returns is checked against SQLite before it is used, so a stale entry (a
//! file re-indexed since) can never reach an answer.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use arrow_array::{
    builder::{FixedSizeListBuilder, Float32Builder},
    Array, ArrayRef, Float32Array, RecordBatch, StringArray,
};
use arrow_schema::{DataType, Field, Schema};
use futures::TryStreamExt;
use lancedb::query::{ExecutableQuery, QueryBase, Select};
use lancedb::{Connection, DistanceType};
use wm_types::{AppError, AppResult, ErrorCode};

fn err(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::Internal, format!("vector index: {e}"))
}

/// A SQL string literal for a LanceDB filter.
fn lit(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn table_name(model_id: &str) -> String {
    let safe: String = model_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("vec_{safe}")
}

fn schema(dim: usize) -> Arc<Schema> {
    Arc::new(Schema::new(vec![
        Field::new("passage_id", DataType::Utf8, false),
        Field::new("collection_id", DataType::Utf8, false),
        Field::new(
            "vector",
            DataType::FixedSizeList(
                Arc::new(Field::new("item", DataType::Float32, true)),
                dim as i32,
            ),
            false,
        ),
    ]))
}

/// One vector to store.
pub struct VectorItem {
    pub passage_id: String,
    pub collection_id: String,
    pub vector: Vec<f32>,
}

#[derive(Clone)]
pub struct VectorIndex {
    db: Connection,
}

impl VectorIndex {
    pub async fn open(dir: &Path) -> AppResult<VectorIndex> {
        std::fs::create_dir_all(dir).map_err(err)?;
        let db = lancedb::connect(dir.to_str().ok_or_else(|| err("path is not UTF-8"))?)
            .execute()
            .await
            .map_err(err)?;
        Ok(VectorIndex { db })
    }

    async fn table(&self, model_id: &str) -> AppResult<Option<lancedb::Table>> {
        let name = table_name(model_id);
        if !self
            .db
            .table_names()
            .execute()
            .await
            .map_err(err)?
            .contains(&name)
        {
            return Ok(None);
        }
        Ok(Some(self.db.open_table(name).execute().await.map_err(err)?))
    }

    /// Add vectors (replacing any earlier vector of the same passage).
    pub async fn add(&self, model_id: &str, items: &[VectorItem]) -> AppResult<()> {
        let Some(first) = items.first() else {
            return Ok(());
        };
        let dim = first.vector.len();
        if items.iter().any(|i| i.vector.len() != dim) {
            return Err(err("vectors of different sizes in one batch"));
        }
        let mut list = FixedSizeListBuilder::new(Float32Builder::new(), dim as i32);
        for i in items {
            list.values().append_slice(&i.vector);
            list.append(true);
        }
        let batch = RecordBatch::try_new(
            schema(dim),
            vec![
                Arc::new(StringArray::from_iter_values(
                    items.iter().map(|i| i.passage_id.as_str()),
                )) as ArrayRef,
                Arc::new(StringArray::from_iter_values(
                    items.iter().map(|i| i.collection_id.as_str()),
                )),
                Arc::new(list.finish()),
            ],
        )
        .map_err(err)?;
        match self.table(model_id).await? {
            Some(t) => {
                let ids: Vec<String> = items.iter().map(|i| lit(&i.passage_id)).collect();
                t.delete(&format!("passage_id IN ({})", ids.join(",")))
                    .await
                    .map_err(err)?;
                t.add(batch).execute().await.map_err(err)?;
            }
            None => {
                self.db
                    .create_table(table_name(model_id), batch)
                    .execute()
                    .await
                    .map_err(err)?;
            }
        }
        Ok(())
    }

    /// The `k` nearest passages of one collection by cosine similarity (best first, similarity 1 = same).
    pub async fn nearest(
        &self,
        model_id: &str,
        collection_id: &str,
        query: &[f32],
        k: usize,
    ) -> AppResult<Vec<(String, f32)>> {
        let Some(t) = self.table(model_id).await? else {
            return Ok(vec![]);
        };
        let batches: Vec<RecordBatch> = t
            .query()
            .nearest_to(query)
            .map_err(err)?
            .distance_type(DistanceType::Cosine)
            .only_if(format!("collection_id = {}", lit(collection_id)))
            .select(Select::columns(&["passage_id"]))
            .limit(k)
            .execute()
            .await
            .map_err(err)?
            .try_collect()
            .await
            .map_err(err)?;
        let mut out = vec![];
        for b in &batches {
            let ids = b
                .column_by_name("passage_id")
                .and_then(|c| c.as_any().downcast_ref::<StringArray>())
                .ok_or_else(|| err("no passage_id column"))?;
            let dist = b
                .column_by_name("_distance")
                .and_then(|c| c.as_any().downcast_ref::<Float32Array>())
                .ok_or_else(|| err("no _distance column"))?;
            for i in 0..b.num_rows() {
                out.push((ids.value(i).to_owned(), 1.0 - dist.value(i)));
            }
        }
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok(out)
    }

    /// Every passage id in the index for a model.
    pub async fn ids(&self, model_id: &str) -> AppResult<HashSet<String>> {
        let Some(t) = self.table(model_id).await? else {
            return Ok(HashSet::new());
        };
        let batches: Vec<RecordBatch> = t
            .query()
            .select(Select::columns(&["passage_id"]))
            .execute()
            .await
            .map_err(err)?
            .try_collect()
            .await
            .map_err(err)?;
        let mut out = HashSet::new();
        for b in &batches {
            if let Some(ids) = b
                .column_by_name("passage_id")
                .and_then(|c| c.as_any().downcast_ref::<StringArray>())
            {
                out.extend((0..ids.len()).map(|i| ids.value(i).to_owned()));
            }
        }
        Ok(out)
    }

    /// Remove vectors of passages that no longer exist. Returns how many were dropped.
    pub async fn remove(&self, model_id: &str, ids: &[String]) -> AppResult<usize> {
        let Some(t) = self.table(model_id).await? else {
            return Ok(0);
        };
        for chunk in ids.chunks(500) {
            let list: Vec<String> = chunk.iter().map(|i| lit(i)).collect();
            t.delete(&format!("passage_id IN ({})", list.join(",")))
                .await
                .map_err(err)?;
        }
        Ok(ids.len())
    }

    pub async fn count(&self, model_id: &str) -> AppResult<usize> {
        match self.table(model_id).await? {
            Some(t) => t.count_rows(None).await.map_err(err),
            None => Ok(0),
        }
    }
}
