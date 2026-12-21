CREATE TABLE IF NOT EXISTS candidate_comparisons (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id),
  judge_provider_id TEXT NOT NULL,
  judge_model TEXT NOT NULL,
  judge_model_ref TEXT NOT NULL,
  winner_draft_id TEXT,
  summary TEXT NOT NULL,
  scores_json TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS candidate_comparisons_task_idx
  ON candidate_comparisons(task_id, created_at DESC);
