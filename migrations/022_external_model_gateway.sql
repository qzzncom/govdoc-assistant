ALTER TABLE privacy_transactions ADD COLUMN task_id TEXT;
ALTER TABLE privacy_transactions ADD COLUMN organization_id TEXT;
ALTER TABLE privacy_transactions ADD COLUMN network_scope TEXT;
ALTER TABLE privacy_transactions ADD COLUMN highest_security_level TEXT;
ALTER TABLE privacy_transactions ADD COLUMN reference_summary_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE privacy_transactions ADD COLUMN policy_notes_json TEXT NOT NULL DEFAULT '[]';

CREATE INDEX IF NOT EXISTS privacy_transactions_task_idx ON privacy_transactions(task_id, created_at DESC);
CREATE INDEX IF NOT EXISTS task_material_items_document_security_idx ON task_material_items(document_id, status, security_level);
