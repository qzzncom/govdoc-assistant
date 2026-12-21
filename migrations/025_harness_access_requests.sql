CREATE TABLE IF NOT EXISTS harness_access_requests (
  id TEXT PRIMARY KEY,
  run_id TEXT NOT NULL REFERENCES agent_runs(id) ON DELETE CASCADE,
  task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
  provider_id TEXT NOT NULL,
  model TEXT NOT NULL,
  network_scope TEXT NOT NULL,
  query TEXT NOT NULL,
  reason TEXT NOT NULL,
  needed_fact TEXT,
  candidates_json TEXT NOT NULL,
  status TEXT NOT NULL,
  approved_document_ids_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  decided_at TEXT
);

CREATE INDEX IF NOT EXISTS harness_access_requests_run_idx ON harness_access_requests(run_id, created_at);
CREATE INDEX IF NOT EXISTS harness_access_requests_task_idx ON harness_access_requests(task_id, created_at DESC);
