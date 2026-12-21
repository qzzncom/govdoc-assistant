DROP INDEX IF EXISTS documents_content_hash_idx;
CREATE INDEX IF NOT EXISTS documents_content_hash_lookup_idx ON documents(content_hash);
CREATE UNIQUE INDEX IF NOT EXISTS documents_source_path_idx ON documents(source_path);
