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

-- La conversation déjà ouverte a pu lire un fichier avant cette version.
INSERT INTO outside_content (conversation_id, since_ms)
SELECT conversations.id, min(audit_log.at_ms)
FROM conversations
JOIN audit_log ON audit_log.at_ms >= conversations.opened_at_ms
WHERE conversations.archived_at_ms IS NULL
  AND audit_log.tool = 'read_file' AND audit_log.outcome = 'succeeded'
GROUP BY conversations.id;
