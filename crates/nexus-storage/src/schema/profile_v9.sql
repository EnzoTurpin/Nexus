-- Version 9 (ADR-0018, D6) : conversations qui contiennent un texte écrit par n'importe qui, comme
-- un fichier lu. La marque suit la conversation, même résumée, et ne se retire pas.
CREATE TABLE outside_content (
    conversation_id INTEGER PRIMARY KEY REFERENCES conversations (id),
    since_ms        INTEGER NOT NULL
) STRICT;
CREATE TRIGGER outside_content_no_update BEFORE UPDATE ON outside_content
BEGIN SELECT RAISE(ABORT, 'contenu extérieur : marque définitive'); END;
CREATE TRIGGER outside_content_no_delete BEFORE DELETE ON outside_content
BEGIN SELECT RAISE(ABORT, 'contenu extérieur : marque définitive'); END;

-- La conversation déjà ouverte a pu lire un fichier avant cette version. Elle est marquée dès que le
-- profil en a lu un : comparer les dates raterait une lecture faite après un recul de l'horloge.
INSERT INTO outside_content (conversation_id, since_ms)
SELECT id, opened_at_ms FROM conversations
WHERE archived_at_ms IS NULL AND EXISTS (
    SELECT 1 FROM audit_log WHERE tool = 'read_file' AND outcome = 'succeeded'
);
