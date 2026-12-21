ALTER TABLE tasks ADD COLUMN generation_plan_json TEXT NOT NULL DEFAULT '{}';

CREATE TABLE IF NOT EXISTS task_outlines (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  version_no INTEGER NOT NULL,
  items_json TEXT NOT NULL,
  origin TEXT NOT NULL,
  parent_outline_id TEXT,
  status TEXT NOT NULL,
  change_summary TEXT,
  reason TEXT,
  approval_opinion TEXT,
  learn INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL,
  approved_at TEXT
);

CREATE UNIQUE INDEX IF NOT EXISTS task_outlines_version_idx ON task_outlines(task_id, version_no);
CREATE INDEX IF NOT EXISTS task_outlines_status_idx ON task_outlines(task_id, status, created_at DESC);

CREATE TABLE IF NOT EXISTS risk_findings (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  draft_version_id TEXT NOT NULL REFERENCES draft_versions(id) ON DELETE CASCADE,
  category TEXT NOT NULL,
  severity TEXT NOT NULL,
  location TEXT NOT NULL,
  excerpt TEXT NOT NULL,
  issue TEXT NOT NULL,
  suggestion TEXT NOT NULL,
  evidence_status TEXT NOT NULL,
  source_refs_json TEXT NOT NULL DEFAULT '[]',
  status TEXT NOT NULL DEFAULT 'pending',
  created_at TEXT NOT NULL,
  reviewed_at TEXT
);

CREATE INDEX IF NOT EXISTS risk_findings_task_idx ON risk_findings(task_id, severity, status, created_at DESC);
