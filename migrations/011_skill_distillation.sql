CREATE TABLE IF NOT EXISTS distillation_runs (
  id TEXT PRIMARY KEY,
  document_ids_json TEXT NOT NULL,
  artifact_types_json TEXT NOT NULL,
  provider_id TEXT NOT NULL,
  model TEXT NOT NULL,
  depth TEXT NOT NULL CHECK (depth IN ('quick','standard','deep')),
  status TEXT NOT NULL CHECK (status IN ('queued','running','review','approved','failed')),
  progress INTEGER NOT NULL DEFAULT 0,
  total_batches INTEGER NOT NULL DEFAULT 0,
  completed_batches INTEGER NOT NULL DEFAULT 0,
  installed_skill_ids_json TEXT NOT NULL DEFAULT '[]',
  error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  completed_at TEXT
);

CREATE TABLE IF NOT EXISTS distillation_cards (
  id TEXT PRIMARY KEY,
  run_id TEXT NOT NULL REFERENCES distillation_runs(id) ON DELETE CASCADE,
  artifact_type TEXT NOT NULL CHECK (artifact_type IN ('method','outline_template','review_rule','expression','example')),
  title TEXT NOT NULL,
  instruction TEXT NOT NULL,
  rationale TEXT NOT NULL,
  doc_types_json TEXT NOT NULL DEFAULT '[]',
  scenarios_json TEXT NOT NULL DEFAULT '[]',
  topic_keywords_json TEXT NOT NULL DEFAULT '[]',
  positive_example TEXT,
  negative_example TEXT,
  source_refs_json TEXT NOT NULL DEFAULT '[]',
  confidence REAL NOT NULL DEFAULT 0.5,
  selected INTEGER NOT NULL DEFAULT 1,
  edited INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_distillation_runs_created_at ON distillation_runs(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_distillation_cards_run_id ON distillation_cards(run_id);
