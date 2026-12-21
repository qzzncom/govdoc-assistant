CREATE TABLE IF NOT EXISTS task_material_sessions (
  id TEXT PRIMARY KEY,
  folder_path TEXT NOT NULL,
  task_id TEXT REFERENCES tasks(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS task_material_items (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES task_material_sessions(id) ON DELETE CASCADE,
  document_id TEXT REFERENCES documents(id) ON DELETE SET NULL,
  stored_path TEXT NOT NULL,
  original_path TEXT,
  title TEXT NOT NULL,
  source_type TEXT,
  security_level TEXT NOT NULL DEFAULT 'internal',
  included INTEGER NOT NULL DEFAULT 1,
  status TEXT NOT NULL CHECK (status IN ('indexed','failed','removed')),
  error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(session_id, stored_path)
);

CREATE INDEX IF NOT EXISTS idx_task_material_sessions_task_id ON task_material_sessions(task_id);
CREATE INDEX IF NOT EXISTS idx_task_material_items_session_id ON task_material_items(session_id);
CREATE INDEX IF NOT EXISTS idx_task_material_items_document_id ON task_material_items(document_id);
