-- M2: passage text lives in SQLite until M4 moves search to LanceDB (embeddings are stubbed in M2).
ALTER TABLE passage ADD COLUMN text TEXT NOT NULL DEFAULT '';
CREATE UNIQUE INDEX source_path ON source(collection_id, path);
