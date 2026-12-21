ALTER TABLE chunks ADD COLUMN embedding_provider TEXT NOT NULL DEFAULT 'local-hash-embedding-v1';
ALTER TABLE chunks ADD COLUMN embedding_model TEXT NOT NULL DEFAULT 'hash-192';
ALTER TABLE chunks ADD COLUMN embedding_updated_at TEXT;

CREATE TABLE IF NOT EXISTS agent_runs (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  provider_id TEXT NOT NULL,
  model TEXT NOT NULL,
  status TEXT NOT NULL,
  prompt TEXT NOT NULL,
  result TEXT,
  error TEXT,
  harness_version TEXT NOT NULL,
  upstream_commit TEXT NOT NULL,
  started_at TEXT NOT NULL,
  completed_at TEXT
);

CREATE INDEX IF NOT EXISTS agent_runs_task_idx ON agent_runs(task_id, started_at DESC);
