-- SAG-Wiki quick search is the only retrieval path. Preserve originals,
-- source locations, existing evidence snapshots and shared credential references.
DELETE FROM app_settings WHERE key IN ('active_embedding','active_retrieval_index_id');
UPDATE app_settings SET value_json=json_remove(value_json,'$.options.generateEmbeddings'),
  updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
  WHERE key IN ('library_settings','library_settings_last_known_good')
    AND json_valid(value_json) AND json_type(value_json,'$.options.generateEmbeddings') IS NOT NULL;

-- Hide retired single-purpose configurations. A shared service keeps its
-- enabled state and every other role (writing, review, transcription, ...).
UPDATE provider_configs SET enabled=0, updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
  WHERE EXISTS (SELECT 1 FROM json_each(roles_json) WHERE value='embedding')
    AND NOT EXISTS (SELECT 1 FROM json_each(roles_json) WHERE value<>'embedding');
UPDATE provider_configs SET roles_json=(
    SELECT json_group_array(value) FROM json_each(provider_configs.roles_json) WHERE value<>'embedding'
  ), updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
  WHERE EXISTS (SELECT 1 FROM json_each(roles_json) WHERE value='embedding')
    AND EXISTS (SELECT 1 FROM json_each(roles_json) WHERE value<>'embedding');

UPDATE retrieval_index_versions SET status='inactive'
  WHERE kind='embedding' AND status IN ('active','building');
UPDATE local_jobs SET status='cancelled', stage='已改用 SAG-Wiki 本地快搜',
  updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'), completed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
  WHERE type IN ('embed','reindex') AND status IN ('queued','running','pausing','paused','failed');

-- The legacy trigram full-text index was only used by hybrid search.
-- Stop indexing each paragraph twice. The independent sag_fts index remains intact.
DROP TRIGGER IF EXISTS chunks_fts_insert;
DROP TRIGGER IF EXISTS chunks_fts_update;
DROP TRIGGER IF EXISTS chunks_fts_delete;
DROP TABLE IF EXISTS chunks_fts;
