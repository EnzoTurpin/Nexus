-- Version 10 (ADR-0019) : la marque de contenu extérieur dit d'où il vient, un fichier ou le web, et
-- les adresses trouvées par une recherche sont gardées : NEXUS n'ouvre qu'elles.
CREATE TABLE outside_content_v10 (
    conversation_id INTEGER NOT NULL REFERENCES conversations (id),
    source          TEXT    NOT NULL CHECK (source IN ('file', 'web')),
    since_ms        INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, source)
) STRICT;
INSERT INTO outside_content_v10 (conversation_id, source, since_ms)
SELECT conversation_id, 'file', since_ms FROM outside_content;
DROP TABLE outside_content;
ALTER TABLE outside_content_v10 RENAME TO outside_content;
CREATE TRIGGER outside_content_no_update BEFORE UPDATE ON outside_content
BEGIN SELECT RAISE(ABORT, 'contenu extérieur : marque définitive'); END;
CREATE TRIGGER outside_content_no_delete BEFORE DELETE ON outside_content
BEGIN SELECT RAISE(ABORT, 'contenu extérieur : marque définitive'); END;

CREATE TABLE web_sources (
    conversation_id INTEGER NOT NULL REFERENCES conversations (id),
    url             TEXT    NOT NULL CHECK (length(url) BETWEEN 8 AND 2048),
    found_at_ms     INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, url)
) STRICT;
