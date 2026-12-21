ALTER TABLE draft_feedback ADD COLUMN application_status TEXT NOT NULL DEFAULT 'pending';
ALTER TABLE draft_feedback ADD COLUMN applied_draft_version_id TEXT;
ALTER TABLE draft_feedback ADD COLUMN applied_at TEXT;

CREATE INDEX IF NOT EXISTS draft_feedback_application_idx
ON draft_feedback(task_id, application_status, created_at DESC);
