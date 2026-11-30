-- M3: the model table from 0001 had no room for "paused" or an error code. It has never held rows, so recreate it.
DROP TABLE model;
CREATE TABLE model (
  id TEXT PRIMARY KEY,               -- catalog id, e.g. qwen3-14b-q4_k_m
  role TEXT NOT NULL CHECK (role IN ('answer','embed','rerank')),
  engine TEXT NOT NULL CHECK (engine IN ('builtin','lmstudio','ollama')),
  path TEXT,
  size_bytes INTEGER,
  sha256 TEXT,
  measured_tps REAL,
  status TEXT NOT NULL CHECK (status IN ('downloading','paused','ready','loaded','failed')),
  error_code TEXT
);
