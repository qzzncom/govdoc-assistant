-- Retire only the former built-in provider. Documents, source locations, SAG
-- passages, external providers and their vector indexes are independent.
DELETE FROM app_settings WHERE key = 'active_embedding'
  AND json_extract(value_json, '$.providerId') = 'local-hash-embedding-v1';
DELETE FROM app_settings WHERE key = 'active_retrieval_index_id'
  AND json_extract(value_json, '$') IN (
    SELECT id FROM retrieval_index_versions WHERE kind='embedding' AND provider_id='local-hash-embedding-v1'
  );
UPDATE retrieval_index_versions SET status='inactive'
  WHERE kind='embedding' AND provider_id='local-hash-embedding-v1' AND status IN ('active','building');
UPDATE chunks SET embedding_json='[]', embedding_provider='none', embedding_model='none', embedding_updated_at=NULL
  WHERE embedding_provider='local-hash-embedding-v1';
UPDATE local_jobs SET status='cancelled', stage='已改用 SAG-Wiki 本地快搜',
  updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'), completed_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
  WHERE type='reindex' AND status IN ('queued','running','pausing','paused','failed')
  AND json_extract(checkpoint_json, '$.providerId')='local-hash-embedding-v1';
UPDATE app_settings SET value_json=json_set(value_json,'$.options.generateEmbeddings',json('false')),
  updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now')
  WHERE key IN ('library_settings','library_settings_last_known_good')
  AND NOT EXISTS (SELECT 1 FROM app_settings WHERE key='active_embedding');
