ALTER TABLE provider_configs ADD COLUMN network_scope TEXT NOT NULL DEFAULT 'cloud';
ALTER TABLE provider_configs ADD COLUMN auth_mode TEXT NOT NULL DEFAULT 'bearer';
ALTER TABLE provider_configs ADD COLUMN capability_tier TEXT NOT NULL DEFAULT 'advanced';

UPDATE provider_configs
SET network_scope = 'device', auth_mode = CASE WHEN credential_ref IS NULL THEN 'none' ELSE 'bearer' END, capability_tier = 'lightweight'
WHERE type = 'local';
