-- Version 4 (ADR-0016) : rappels du profil. Leur texte ne quitte jamais cette base ; le registre
-- commun n'en garde que l'instant.
CREATE TABLE reminders (
    -- AUTOINCREMENT : l'identifiant recopié dans le registre ne désigne jamais un autre rappel.
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    text          TEXT    NOT NULL CHECK (length(trim(text)) > 0 AND length(text) <= 200),
    due_at_ms     INTEGER NOT NULL,
    state         TEXT    NOT NULL DEFAULT 'pending'
                          CHECK (state IN ('pending', 'notified', 'missed', 'cancelled')),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;
CREATE INDEX reminders_pending ON reminders (state, due_at_ms);
