CREATE TABLE IF NOT EXISTS chunk_embedding_versions (
  index_id TEXT NOT NULL REFERENCES retrieval_index_versions(id) ON DELETE CASCADE,
  chunk_id TEXT NOT NULL REFERENCES chunks(id) ON DELETE CASCADE,
  embedding_json TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY(index_id,chunk_id)
);

CREATE INDEX IF NOT EXISTS chunk_embedding_versions_chunk_idx
ON chunk_embedding_versions(chunk_id,index_id);
