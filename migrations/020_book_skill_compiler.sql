ALTER TABLE distillation_runs ADD COLUMN purpose TEXT NOT NULL DEFAULT 'all';
ALTER TABLE distillation_runs ADD COLUMN operation TEXT NOT NULL DEFAULT 'create';
ALTER TABLE distillation_runs ADD COLUMN target_skill_id TEXT;
ALTER TABLE distillation_runs ADD COLUMN stage TEXT NOT NULL DEFAULT 'queued';
ALTER TABLE distillation_runs ADD COLUMN estimated_input_tokens INTEGER NOT NULL DEFAULT 0;
ALTER TABLE distillation_runs ADD COLUMN estimated_output_tokens INTEGER NOT NULL DEFAULT 0;
ALTER TABLE distillation_runs ADD COLUMN structure_json TEXT NOT NULL DEFAULT '[]';
ALTER TABLE distillation_runs ADD COLUMN synthesis_json TEXT;

CREATE TABLE IF NOT EXISTS distillation_chapters (
  id TEXT PRIMARY KEY,
  run_id TEXT NOT NULL REFERENCES distillation_runs(id) ON DELETE CASCADE,
  document_id TEXT NOT NULL,
  title TEXT NOT NULL,
  chapter_order INTEGER NOT NULL,
  source_locations_json TEXT NOT NULL DEFAULT '[]',
  summary TEXT NOT NULL DEFAULT '',
  frameworks_json TEXT NOT NULL DEFAULT '[]',
  decision_rules_json TEXT NOT NULL DEFAULT '[]',
  anti_patterns_json TEXT NOT NULL DEFAULT '[]',
  source_refs_json TEXT NOT NULL DEFAULT '[]',
  status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','completed','failed')),
  error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_distillation_chapters_run_order ON distillation_chapters(run_id, chapter_order);
