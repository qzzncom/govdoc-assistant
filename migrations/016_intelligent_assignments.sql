CREATE TABLE IF NOT EXISTS assignment_sessions (
  id TEXT PRIMARY KEY,
  organization_id TEXT NOT NULL REFERENCES organizations(id),
  status TEXT NOT NULL CHECK (status IN ('intake','clarifying','ready','confirmed','converted')),
  material_session_id TEXT NOT NULL REFERENCES task_material_sessions(id),
  provider_id TEXT NOT NULL,
  model TEXT NOT NULL,
  privacy_mode TEXT NOT NULL,
  state_json TEXT NOT NULL,
  task_id TEXT REFERENCES tasks(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS assignment_messages (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES assignment_sessions(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user','assistant')),
  kind TEXT NOT NULL CHECK (kind IN ('text','welcome','analysis')),
  content TEXT NOT NULL,
  payload_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS assignment_sessions_updated_idx ON assignment_sessions(updated_at DESC);
CREATE INDEX IF NOT EXISTS assignment_messages_session_idx ON assignment_messages(session_id, created_at);
