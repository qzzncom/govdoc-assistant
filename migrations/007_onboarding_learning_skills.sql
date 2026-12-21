CREATE TABLE IF NOT EXISTS learning_samples (
  id TEXT PRIMARY KEY,
  scope TEXT NOT NULL,
  selected_text TEXT,
  suggestion TEXT NOT NULL,
  replacement_text TEXT,
  reason TEXT NOT NULL,
  category TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  source_task_id TEXT,
  source_draft_version_id TEXT,
  source_skill TEXT,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS learning_samples_enabled_idx ON learning_samples(enabled, created_at DESC);

INSERT OR IGNORE INTO learning_samples
  (id, scope, selected_text, suggestion, replacement_text, reason, category, enabled, source_task_id, source_draft_version_id, source_skill, created_at)
SELECT id, scope, selected_text, suggestion, replacement_text, reason, category, 1, task_id, draft_version_id, NULL, created_at
FROM draft_feedback
WHERE learn = 1;
