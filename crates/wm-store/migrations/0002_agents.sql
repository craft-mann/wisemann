-- Apps and scripts that connected to the local socket (spec 04, FR-AGT-06).
CREATE TABLE agent_client (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,                -- declared in `hello`
  path TEXT NOT NULL,                -- executable path seen by the daemon
  approved INTEGER NOT NULL DEFAULT 0,
  allow_read INTEGER NOT NULL DEFAULT 0,
  first_seen INTEGER NOT NULL,
  last_used INTEGER,
  UNIQUE (name, path)
);

-- Agent activity log (FR-AGT-08): ids and codes only, never questions, answers or document text.
CREATE TABLE agent_activity (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at INTEGER NOT NULL,
  client TEXT NOT NULL,
  action TEXT NOT NULL,
  result TEXT NOT NULL
);
CREATE INDEX agent_activity_at ON agent_activity(at);
