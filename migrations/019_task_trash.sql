ALTER TABLE tasks ADD COLUMN deleted_at TEXT;

CREATE INDEX IF NOT EXISTS tasks_deleted_at_idx
  ON tasks(deleted_at, created_at DESC);
