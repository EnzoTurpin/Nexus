-- Version 3 (ADR-0016) : tâches du profil, avec une échéance civile facultative.
CREATE TABLE tasks (
    -- AUTOINCREMENT : un identifiant lu par le modèle ne désigne jamais une autre tâche plus tard.
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    title         TEXT    NOT NULL CHECK (length(trim(title)) > 0 AND length(title) <= 200),
    -- Date civile « AAAA-MM-JJ », sans heure ni notification.
    due_date      TEXT    CHECK (due_date IS NULL OR due_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    done_at_ms    INTEGER,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;
CREATE INDEX tasks_open ON tasks (done_at_ms, due_date);

-- L'index de la mémoire efface lui aussi les textes oubliés ou modifiés (comme celui des notes,
-- v2), puis réécrit ses pages existantes.
INSERT INTO memories_fts (memories_fts, rank) VALUES ('secure-delete', 1);
INSERT INTO memories_fts (memories_fts) VALUES ('optimize');
