-- Version 11 (ADR-0022) : la marque de contenu extérieur peut aussi venir de l'écran.
CREATE TABLE outside_content_v11 (
    conversation_id INTEGER NOT NULL REFERENCES conversations (id),
    source          TEXT    NOT NULL CHECK (source IN ('file', 'web', 'screen')),
    since_ms        INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, source)
) STRICT;
INSERT INTO outside_content_v11 (conversation_id, source, since_ms)
SELECT conversation_id, source, since_ms FROM outside_content;
DROP TABLE outside_content;
ALTER TABLE outside_content_v11 RENAME TO outside_content;
CREATE TRIGGER outside_content_no_update BEFORE UPDATE ON outside_content
BEGIN SELECT RAISE(ABORT, 'contenu extérieur : marque définitive'); END;
CREATE TRIGGER outside_content_no_delete BEFORE DELETE ON outside_content
BEGIN SELECT RAISE(ABORT, 'contenu extérieur : marque définitive'); END;
