CREATE TABLE sag_passages (
  id INTEGER PRIMARY KEY,
  chunk_id TEXT NOT NULL UNIQUE REFERENCES chunks(id) ON DELETE CASCADE,
  dirty INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX sag_pending ON sag_passages(id) WHERE dirty=1;
CREATE VIRTUAL TABLE sag_fts USING fts5(title, heading, body, content='', contentless_delete=1);

-- Track changes using plain SQL so other writers need no custom tokenizer.
CREATE TRIGGER sag_delete_passage AFTER DELETE ON sag_passages BEGIN
  DELETE FROM sag_fts WHERE rowid=OLD.id;
END;
CREATE TRIGGER sag_insert_chunk AFTER INSERT ON chunks
WHEN EXISTS (SELECT 1 FROM app_settings WHERE key='sag_quick_index_ready') BEGIN
  INSERT INTO sag_passages(chunk_id) VALUES(NEW.id);
END;
CREATE TRIGGER sag_update_chunk AFTER UPDATE OF text,section_path ON chunks BEGIN
  UPDATE sag_passages SET dirty=1 WHERE chunk_id=NEW.id;
END;
CREATE TRIGGER sag_update_title AFTER UPDATE OF title ON documents WHEN NEW.title IS NOT OLD.title BEGIN
  UPDATE sag_passages SET dirty=1 WHERE chunk_id IN (SELECT id FROM chunks WHERE document_id=NEW.id);
END;
