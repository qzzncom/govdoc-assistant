ALTER TABLE learning_samples ADD COLUMN source_skill_id TEXT;

CREATE TABLE IF NOT EXISTS installed_skills (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  enabled INTEGER NOT NULL DEFAULT 1,
  match_mode TEXT NOT NULL DEFAULT 'auto',
  organization_id TEXT,
  doc_types_json TEXT NOT NULL DEFAULT '[]',
  scenarios_json TEXT NOT NULL DEFAULT '[]',
  topic_keywords_json TEXT NOT NULL DEFAULT '[]',
  priority INTEGER NOT NULL DEFAULT 50,
  manifest_json TEXT NOT NULL DEFAULT '{}',
  installed_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO installed_skills
  (id,name,description,version,enabled,match_mode,doc_types_json,scenarios_json,topic_keywords_json,priority,manifest_json,installed_at,updated_at)
SELECT source_skill, source_skill, '由旧版本迁移的 Skill', 1, 1, 'auto', '[]', '[]', '[]', 50, '{}', MIN(created_at), MAX(created_at)
FROM learning_samples WHERE source_skill IS NOT NULL AND source_skill <> '' GROUP BY source_skill;

UPDATE learning_samples SET source_skill_id=source_skill WHERE source_skill_id IS NULL AND source_skill IS NOT NULL AND source_skill <> '';

CREATE TABLE IF NOT EXISTS task_skill_selections (
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  skill_id TEXT NOT NULL REFERENCES installed_skills(id) ON DELETE CASCADE,
  source TEXT NOT NULL,
  match_score REAL NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  PRIMARY KEY(task_id, skill_id)
);

CREATE INDEX IF NOT EXISTS installed_skills_enabled_idx ON installed_skills(enabled, match_mode, priority DESC);
CREATE INDEX IF NOT EXISTS learning_samples_skill_idx ON learning_samples(source_skill_id, enabled, created_at DESC);
