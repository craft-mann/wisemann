-- Schema from spec 02 "Data model and storage". Ids are ULIDs. Times are unix seconds.

CREATE TABLE collection (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  strict_citations INTEGER NOT NULL DEFAULT 1,
  embed_model_id TEXT NOT NULL       -- vectors are only comparable within one embedding model
);

CREATE TABLE source (                -- a folder or single file the user added
  id TEXT PRIMARY KEY,
  collection_id TEXT NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  path TEXT NOT NULL,                -- absolute path; security-scoped bookmark in `bookmark`
  bookmark BLOB,
  kind TEXT NOT NULL CHECK (kind IN ('folder','file')),
  recursive INTEGER NOT NULL DEFAULT 1,
  watching INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE file (
  id TEXT PRIMARY KEY,
  source_id TEXT NOT NULL REFERENCES source(id) ON DELETE CASCADE,
  path TEXT NOT NULL UNIQUE,
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  mtime INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('queued','indexing','ok','needs_ocr','failed','unsupported')),
  error_code TEXT,                   -- e.g. PDF_ENCRYPTED, FILE_LOCKED
  pages INTEGER,
  indexed_at INTEGER
);

CREATE TABLE passage (
  id TEXT PRIMARY KEY,               -- same id as the LanceDB row
  file_id TEXT NOT NULL REFERENCES file(id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  page INTEGER,
  section TEXT,
  char_start INTEGER NOT NULL,
  char_end INTEGER NOT NULL,
  token_count INTEGER NOT NULL
);

CREATE TABLE thread (
  id TEXT PRIMARY KEY,
  collection_id TEXT NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  created_at INTEGER NOT NULL
);

CREATE TABLE message (
  id TEXT PRIMARY KEY,
  thread_id TEXT NOT NULL REFERENCES thread(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user','assistant')),
  content TEXT NOT NULL,             -- assistant: Markdown with [n] markers
  status TEXT NOT NULL CHECK (status IN ('complete','stopped','not_found','error')),
  model_id TEXT,
  latency_ms INTEGER,
  created_at INTEGER NOT NULL
);

CREATE TABLE citation (
  message_id TEXT NOT NULL REFERENCES message(id) ON DELETE CASCADE,
  n INTEGER NOT NULL,                -- the number shown in the answer
  passage_id TEXT NOT NULL,
  file_sha256 TEXT NOT NULL,         -- detects "file changed since this answer"
  span_start INTEGER NOT NULL,
  span_end INTEGER NOT NULL,
  verified INTEGER NOT NULL,
  PRIMARY KEY (message_id, n)
);

-- History search (FR-HIS-02). External-content FTS5 table kept in step by triggers.
CREATE VIRTUAL TABLE message_fts USING fts5(content, content='message', content_rowid='rowid');
CREATE TRIGGER message_ai AFTER INSERT ON message BEGIN
  INSERT INTO message_fts(rowid, content) VALUES (new.rowid, new.content);
END;
CREATE TRIGGER message_ad AFTER DELETE ON message BEGIN
  INSERT INTO message_fts(message_fts, rowid, content) VALUES ('delete', old.rowid, old.content);
END;
CREATE TRIGGER message_au AFTER UPDATE ON message BEGIN
  INSERT INTO message_fts(message_fts, rowid, content) VALUES ('delete', old.rowid, old.content);
  INSERT INTO message_fts(rowid, content) VALUES (new.rowid, new.content);
END;

CREATE TABLE model (
  id TEXT PRIMARY KEY,               -- catalog id, e.g. qwen3-14b-q4_k_m
  role TEXT NOT NULL CHECK (role IN ('answer','embed','rerank')),
  engine TEXT NOT NULL CHECK (engine IN ('builtin','lmstudio','ollama')),
  path TEXT,
  size_bytes INTEGER,
  sha256 TEXT,
  measured_tps REAL,
  status TEXT NOT NULL CHECK (status IN ('downloading','ready','loaded','failed'))
);

CREATE TABLE job (                   -- durable queue for indexing and downloads
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('index_file','delete_file','download_model')),
  payload TEXT NOT NULL,             -- JSON
  state TEXT NOT NULL CHECK (state IN ('queued','running','done','failed','paused')),
  attempts INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);

CREATE INDEX file_source ON file(source_id);
CREATE INDEX passage_file ON passage(file_id);
CREATE INDEX message_thread ON message(thread_id, created_at);
CREATE INDEX job_state ON job(state, updated_at);
