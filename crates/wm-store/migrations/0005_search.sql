-- M4 groundwork: vectors and keyword search live in SQLite for now (brute-force cosine is fast enough:
-- 100,000 passages x 1,024 dimensions is about 100 M multiply-adds). LanceDB stays an option, see docs/development/m4-notes.md.
CREATE TABLE passage_vec (
  passage_id TEXT PRIMARY KEY REFERENCES passage(id) ON DELETE CASCADE,
  model_id TEXT NOT NULL,            -- vectors from different models can't be compared
  dim INTEGER NOT NULL,
  vec BLOB NOT NULL                  -- little-endian f32, L2-normalised
);

-- Keyword search (BM25). unicode61 with diacritics removed, so "tieng viet" finds "tiếng Việt".
CREATE VIRTUAL TABLE passage_fts USING fts5(text, content='passage', content_rowid='rowid', tokenize='unicode61 remove_diacritics 2');
CREATE TRIGGER passage_ai AFTER INSERT ON passage BEGIN
  INSERT INTO passage_fts(rowid, text) VALUES (new.rowid, new.text);
END;
CREATE TRIGGER passage_ad AFTER DELETE ON passage BEGIN
  INSERT INTO passage_fts(passage_fts, rowid, text) VALUES ('delete', old.rowid, old.text);
END;
CREATE TRIGGER passage_au AFTER UPDATE OF text ON passage BEGIN
  INSERT INTO passage_fts(passage_fts, rowid, text) VALUES ('delete', old.rowid, old.text);
  INSERT INTO passage_fts(rowid, text) VALUES (new.rowid, new.text);
END;
-- Passages indexed in M2 predate the table: index them now.
INSERT INTO passage_fts(rowid, text) SELECT rowid, text FROM passage;
