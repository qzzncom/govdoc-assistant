CREATE TABLE IF NOT EXISTS library_files (
  source_path TEXT PRIMARY KEY,
  knowledge_role TEXT NOT NULL,
  size INTEGER NOT NULL,
  mtime_ms REAL NOT NULL,
  content_hash TEXT,
  document_id TEXT,
  markdown_path TEXT,
  status TEXT NOT NULL,
  conversion TEXT,
  error TEXT,
  scanned_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS library_files_status_idx ON library_files(status, scanned_at DESC);

CREATE TABLE IF NOT EXISTS draft_feedback (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  draft_version_id TEXT NOT NULL REFERENCES draft_versions(id) ON DELETE CASCADE,
  scope TEXT NOT NULL,
  selection_start INTEGER,
  selection_end INTEGER,
  selected_text TEXT,
  suggestion TEXT NOT NULL,
  replacement_text TEXT,
  reason TEXT NOT NULL,
  category TEXT NOT NULL,
  learn INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS draft_feedback_task_idx ON draft_feedback(task_id, created_at DESC);
