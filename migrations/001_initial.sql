CREATE TABLE IF NOT EXISTS schema_migrations (version TEXT PRIMARY KEY, applied_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS organizations (
  id TEXT PRIMARY KEY, full_name TEXT NOT NULL, short_name TEXT, level TEXT, region TEXT,
  profile_json TEXT NOT NULL, local_only_json TEXT NOT NULL, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS documents (
  id TEXT PRIMARY KEY, title TEXT NOT NULL, source_path TEXT NOT NULL, source_type TEXT NOT NULL,
  content TEXT NOT NULL, doc_type TEXT, issuer TEXT, document_date TEXT, knowledge_role TEXT NOT NULL,
  security_level TEXT NOT NULL, content_hash TEXT NOT NULL, metadata_json TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS documents_content_hash_idx ON documents(content_hash);
CREATE TABLE IF NOT EXISTS chunks (
  id TEXT PRIMARY KEY, document_id TEXT NOT NULL REFERENCES documents(id), section_path TEXT NOT NULL,
  paragraph_index INTEGER NOT NULL, text TEXT NOT NULL, token_count INTEGER NOT NULL, source_location TEXT NOT NULL,
  embedding_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS chunks_document_id_idx ON chunks(document_id);
CREATE TABLE IF NOT EXISTS tasks (
  id TEXT PRIMARY KEY, organization_id TEXT NOT NULL REFERENCES organizations(id), title TEXT NOT NULL,
  doc_type TEXT NOT NULL, topic TEXT NOT NULL, requirements TEXT, source_document_ids_json TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS draft_versions (
  id TEXT PRIMARY KEY, task_id TEXT NOT NULL REFERENCES tasks(id), version_no INTEGER NOT NULL, origin TEXT NOT NULL,
  parent_version_id TEXT, outline_json TEXT NOT NULL, content TEXT NOT NULL, evidence_pack_json TEXT NOT NULL,
  model_ref TEXT NOT NULL, created_at TEXT NOT NULL, UNIQUE(task_id, version_no)
);
CREATE TABLE IF NOT EXISTS external_calls (
  id TEXT PRIMARY KEY, provider_id TEXT NOT NULL, request_hash TEXT NOT NULL, privacy_mode TEXT NOT NULL,
  redaction_summary_json TEXT NOT NULL, status TEXT NOT NULL, created_at TEXT NOT NULL
);
