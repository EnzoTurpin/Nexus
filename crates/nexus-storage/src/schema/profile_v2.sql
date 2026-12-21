-- Version 2 (ADR-0016) : notes du profil, modifiables et cherchables sans accents.
CREATE TABLE notes (
    id            INTEGER PRIMARY KEY,
    body          TEXT    NOT NULL CHECK (length(trim(body)) > 0 AND length(body) <= 2000),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;
CREATE INDEX notes_updated ON notes (updated_at_ms DESC);
CREATE VIRTUAL TABLE notes_fts USING fts5 (
    body, content = 'notes', content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);
-- Un texte modifié ou supprimé est effacé de l'index, pas seulement masqué (SQLite 3.42+).
INSERT INTO notes_fts (notes_fts, rank) VALUES ('secure-delete', 1);
CREATE TRIGGER notes_fts_insert AFTER INSERT ON notes BEGIN
    INSERT INTO notes_fts (rowid, body) VALUES (NEW.id, NEW.body);
END;
CREATE TRIGGER notes_fts_delete AFTER DELETE ON notes BEGIN
    INSERT INTO notes_fts (notes_fts, rowid, body) VALUES ('delete', OLD.id, OLD.body);
END;
CREATE TRIGGER notes_fts_update AFTER UPDATE ON notes BEGIN
    INSERT INTO notes_fts (notes_fts, rowid, body) VALUES ('delete', OLD.id, OLD.body);
    INSERT INTO notes_fts (rowid, body) VALUES (NEW.id, NEW.body);
END;
