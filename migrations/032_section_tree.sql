-- A node covers an inclusive range of original chunks. Keep only headings
-- and references here: excerpts and page anchors still come from chunks.
CREATE TABLE section_nodes (
  id INTEGER PRIMARY KEY,
  document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  parent_id INTEGER REFERENCES section_nodes(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  path_json TEXT NOT NULL,
  first_no INTEGER NOT NULL,
  anchor_no INTEGER NOT NULL,
  last_no INTEGER NOT NULL
);
CREATE INDEX section_order ON section_nodes(document_id,first_no);
CREATE INDEX section_parent ON section_nodes(parent_id);
CREATE TABLE section_members (
  chunk_id TEXT PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
  node_id INTEGER NOT NULL REFERENCES section_nodes(id) ON DELETE CASCADE,
  document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL,
  UNIQUE(document_id,ordinal)
);
CREATE INDEX section_leaf ON section_members(node_id);
CREATE VIRTUAL TABLE section_fts USING fts5(heading, ancestry, content='', contentless_delete=1);
CREATE TRIGGER section_delete AFTER DELETE ON section_nodes BEGIN
  DELETE FROM section_fts WHERE rowid=OLD.id;
END;

-- Backfill from the saved text, including files that are no longer on disk.
CREATE TABLE section_pending (document_id TEXT PRIMARY KEY REFERENCES documents(id) ON DELETE CASCADE);
INSERT INTO section_pending SELECT id FROM documents;
CREATE TRIGGER section_new AFTER INSERT ON chunks BEGIN
  INSERT INTO section_pending SELECT NEW.document_id WHERE NOT EXISTS (SELECT 1 FROM section_pending WHERE document_id=NEW.document_id);
END;
CREATE TRIGGER section_changed AFTER UPDATE OF text,section_path,source_json,paragraph_index ON chunks BEGIN
  INSERT INTO section_pending SELECT NEW.document_id WHERE NOT EXISTS (SELECT 1 FROM section_pending WHERE document_id=NEW.document_id);
END;
CREATE TRIGGER section_removed AFTER DELETE ON chunks BEGIN
  INSERT INTO section_pending SELECT id FROM documents WHERE id=OLD.document_id AND NOT EXISTS (SELECT 1 FROM section_pending WHERE document_id=OLD.document_id);
END;
INSERT INTO app_settings(key, value_json, updated_at) VALUES('section_index_version','1',datetime('now'));
