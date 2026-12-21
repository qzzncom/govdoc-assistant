CREATE TABLE IF NOT EXISTS retrieval_index_versions (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  provider_id TEXT,
  model TEXT,
  dimensions INTEGER,
  status TEXT NOT NULL,
  document_count INTEGER NOT NULL DEFAULT 0,
  chunk_count INTEGER NOT NULL DEFAULT 0,
  metrics_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  activated_at TEXT
);

CREATE TABLE IF NOT EXISTS retrieval_runs (
  id TEXT PRIMARY KEY,
  task_id TEXT,
  query TEXT NOT NULL,
  intent TEXT NOT NULL,
  filters_json TEXT NOT NULL,
  sparse_count INTEGER NOT NULL DEFAULT 0,
  dense_count INTEGER NOT NULL DEFAULT 0,
  reranked INTEGER NOT NULL DEFAULT 0,
  result_ids_json TEXT NOT NULL,
  duration_ms INTEGER NOT NULL,
  created_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
  chunk_id UNINDEXED,
  text,
  section_path,
  document_title,
  tokenize='trigram'
);

INSERT INTO chunks_fts(chunk_id,text,section_path,document_title)
SELECT c.id,c.text,c.section_path,d.title
FROM chunks c JOIN documents d ON d.id=c.document_id
WHERE NOT EXISTS (SELECT 1 FROM chunks_fts f WHERE f.chunk_id=c.id);

CREATE TRIGGER IF NOT EXISTS chunks_fts_insert AFTER INSERT ON chunks BEGIN
  INSERT INTO chunks_fts(chunk_id,text,section_path,document_title)
  SELECT NEW.id,NEW.text,NEW.section_path,d.title FROM documents d WHERE d.id=NEW.document_id;
END;

CREATE TRIGGER IF NOT EXISTS chunks_fts_delete AFTER DELETE ON chunks BEGIN
  DELETE FROM chunks_fts WHERE chunk_id=OLD.id;
END;

CREATE TRIGGER IF NOT EXISTS chunks_fts_update AFTER UPDATE OF text,section_path ON chunks BEGIN
  DELETE FROM chunks_fts WHERE chunk_id=OLD.id;
  INSERT INTO chunks_fts(chunk_id,text,section_path,document_title)
  SELECT NEW.id,NEW.text,NEW.section_path,d.title FROM documents d WHERE d.id=NEW.document_id;
END;

ALTER TABLE chunks ADD COLUMN source_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE chunks ADD COLUMN extraction_method TEXT NOT NULL DEFAULT 'native';
ALTER TABLE chunks ADD COLUMN extraction_confidence REAL;
ALTER TABLE chunks ADD COLUMN parent_chunk_id TEXT;

CREATE TABLE IF NOT EXISTS evidence_claims (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  statement TEXT NOT NULL,
  normalized_value TEXT,
  unit TEXT,
  period TEXT,
  required INTEGER NOT NULL DEFAULT 0,
  risk_level TEXT NOT NULL,
  status TEXT NOT NULL,
  user_decision TEXT,
  user_note TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS evidence_claims_task_idx
ON evidence_claims(task_id,risk_level,status,created_at);

CREATE TABLE IF NOT EXISTS evidence_claim_sources (
  id TEXT PRIMARY KEY,
  claim_id TEXT NOT NULL REFERENCES evidence_claims(id) ON DELETE CASCADE,
  document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  chunk_id TEXT NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
  relation TEXT NOT NULL,
  source_location TEXT NOT NULL,
  excerpt TEXT NOT NULL,
  confidence REAL NOT NULL,
  created_at TEXT NOT NULL,
  UNIQUE(claim_id,chunk_id,relation)
);

CREATE TABLE IF NOT EXISTS evidence_snapshots (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  status TEXT NOT NULL,
  readiness_json TEXT NOT NULL,
  claims_json TEXT NOT NULL,
  evidence_pack_json TEXT NOT NULL,
  content_hash TEXT NOT NULL,
  frozen INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS evidence_snapshots_task_idx
ON evidence_snapshots(task_id,created_at DESC);

CREATE TABLE IF NOT EXISTS generation_runs (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  draft_version_id TEXT,
  mode TEXT NOT NULL,
  status TEXT NOT NULL,
  provider_id TEXT,
  model TEXT,
  model_role TEXT NOT NULL,
  prompt_id TEXT NOT NULL,
  prompt_version TEXT NOT NULL,
  evidence_snapshot_id TEXT,
  skill_ids_json TEXT NOT NULL DEFAULT '[]',
  learning_rule_ids_json TEXT NOT NULL DEFAULT '[]',
  privacy_transaction_id TEXT,
  input_tokens INTEGER,
  output_tokens INTEGER,
  estimated_cost REAL,
  duration_ms INTEGER,
  retry_count INTEGER NOT NULL DEFAULT 0,
  output_hash TEXT,
  error_code TEXT,
  error_message TEXT,
  started_at TEXT NOT NULL,
  completed_at TEXT
);

CREATE INDEX IF NOT EXISTS generation_runs_task_idx
ON generation_runs(task_id,started_at DESC);

CREATE TABLE IF NOT EXISTS review_sessions_v2 (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  draft_version_id TEXT NOT NULL REFERENCES draft_versions(id) ON DELETE CASCADE,
  mode TEXT NOT NULL,
  status TEXT NOT NULL,
  provider_id TEXT,
  model TEXT,
  reviewer_ids_json TEXT NOT NULL,
  summary TEXT,
  created_at TEXT NOT NULL,
  completed_at TEXT
);

CREATE TABLE IF NOT EXISTS reviewer_runs (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES review_sessions_v2(id) ON DELETE CASCADE,
  reviewer_id TEXT NOT NULL,
  provider_id TEXT,
  model TEXT,
  status TEXT NOT NULL,
  comment_ids_json TEXT NOT NULL DEFAULT '[]',
  error TEXT,
  started_at TEXT NOT NULL,
  completed_at TEXT
);

CREATE TABLE IF NOT EXISTS review_comment_meta (
  comment_id TEXT PRIMARY KEY REFERENCES review_comments(id) ON DELETE CASCADE,
  session_id TEXT,
  engine_type TEXT NOT NULL,
  risk_type TEXT,
  target_block_ids_json TEXT NOT NULL DEFAULT '[]',
  evidence_ids_json TEXT NOT NULL DEFAULT '[]',
  basis TEXT NOT NULL DEFAULT 'rule'
);

CREATE TABLE IF NOT EXISTS learning_rule_meta (
  sample_id TEXT PRIMARY KEY REFERENCES learning_samples(id) ON DELETE CASCADE,
  rule_kind TEXT NOT NULL,
  scope_type TEXT NOT NULL,
  scope_id TEXT,
  status TEXT NOT NULL,
  evidence_count INTEGER NOT NULL DEFAULT 1,
  confidence REAL NOT NULL DEFAULT 0.6,
  contradiction_group TEXT,
  last_used_at TEXT,
  last_confirmed_at TEXT,
  updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS learning_rule_meta_status_idx
ON learning_rule_meta(status,scope_type,scope_id);

CREATE TABLE IF NOT EXISTS gold_documents (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  draft_version_id TEXT NOT NULL REFERENCES draft_versions(id) ON DELETE CASCADE,
  evidence_snapshot_id TEXT,
  publication_status TEXT NOT NULL,
  facts_confirmed INTEGER NOT NULL DEFAULT 0,
  style_gold INTEGER NOT NULL DEFAULT 0,
  eval_sample INTEGER NOT NULL DEFAULT 0,
  note TEXT,
  created_at TEXT NOT NULL,
  UNIQUE(draft_version_id)
);

CREATE TABLE IF NOT EXISTS privacy_transactions (
  id TEXT PRIMARY KEY,
  provider_id TEXT NOT NULL,
  model TEXT,
  purpose TEXT NOT NULL,
  privacy_mode TEXT NOT NULL,
  status TEXT NOT NULL,
  redaction_summary_json TEXT NOT NULL,
  request_hash TEXT NOT NULL,
  response_hash TEXT,
  placeholder_check_json TEXT NOT NULL DEFAULT '{}',
  preview_required INTEGER NOT NULL DEFAULT 0,
  user_confirmed_at TEXT,
  duration_ms INTEGER,
  error TEXT,
  created_at TEXT NOT NULL,
  completed_at TEXT
);

CREATE TABLE IF NOT EXISTS local_jobs (
  id TEXT PRIMARY KEY,
  type TEXT NOT NULL,
  status TEXT NOT NULL,
  stage TEXT NOT NULL,
  total_units INTEGER,
  completed_units INTEGER NOT NULL DEFAULT 0,
  current_item TEXT,
  checkpoint_json TEXT NOT NULL DEFAULT '{}',
  retry_count INTEGER NOT NULL DEFAULT 0,
  max_retries INTEGER NOT NULL DEFAULT 3,
  error_code TEXT,
  error_message TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  completed_at TEXT
);

CREATE INDEX IF NOT EXISTS local_jobs_status_idx
ON local_jobs(status,updated_at DESC);

CREATE TABLE IF NOT EXISTS template_specs (
  template_id TEXT PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE,
  schema_version INTEGER NOT NULL,
  slots_json TEXT NOT NULL,
  constraints_json TEXT NOT NULL,
  validation_json TEXT NOT NULL DEFAULT '{}',
  status TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS eval_runs (
  id TEXT PRIMARY KEY,
  suite TEXT NOT NULL,
  baseline_id TEXT,
  status TEXT NOT NULL,
  metrics_json TEXT NOT NULL,
  failures_json TEXT NOT NULL,
  environment_json TEXT NOT NULL,
  started_at TEXT NOT NULL,
  completed_at TEXT
);
