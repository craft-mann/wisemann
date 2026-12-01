-- Vectors move to LanceDB (crates/wm-retrieve, data_dir/vectors). This table stays as the ledger of which
-- passages are embedded with which model: it cascades with passages, and drives the backfill queue.
-- Existing rows are dropped so every passage is embedded again into the new index.
DELETE FROM passage_vec;
ALTER TABLE passage_vec DROP COLUMN vec;
