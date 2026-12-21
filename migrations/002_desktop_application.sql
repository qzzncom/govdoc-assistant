ALTER TABLE tasks ADD COLUMN task_brief_json TEXT NOT NULL DEFAULT '{}';

CREATE TABLE IF NOT EXISTS provider_configs (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  type TEXT NOT NULL,
  endpoint TEXT,
  credential_ref TEXT,
  enabled INTEGER NOT NULL DEFAULT 1,
  default_model TEXT,
  roles_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS reviewer_profiles (
  id TEXT PRIMARY KEY,
  organization_id TEXT NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
  display_name TEXT NOT NULL,
  role_type TEXT NOT NULL,
  org_unit TEXT,
  business_scope_json TEXT NOT NULL,
  review_focus_json TEXT NOT NULL,
  must_check_json TEXT NOT NULL,
  local_only INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS review_comments (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  draft_version_id TEXT NOT NULL REFERENCES draft_versions(id) ON DELETE CASCADE,
  reviewer_json TEXT NOT NULL,
  category TEXT NOT NULL,
  location TEXT NOT NULL,
  issue TEXT NOT NULL,
  suggestion TEXT NOT NULL,
  confidence REAL NOT NULL,
  user_action TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS review_comments_task_idx ON review_comments(task_id);
