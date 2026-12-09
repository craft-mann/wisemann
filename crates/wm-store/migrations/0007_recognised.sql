-- 1 when a passage's text came from text recognition of a scan (FR-COL-08), shown as "recognised from a scan".
ALTER TABLE passage ADD COLUMN recognised INTEGER NOT NULL DEFAULT 0;
