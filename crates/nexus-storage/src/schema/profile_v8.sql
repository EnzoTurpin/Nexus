-- Version 8 (ADR-0018) : dossiers où NEXUS pourra lire et ranger des fichiers. Aucun au départ.
CREATE TABLE allowed_folders (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    path        TEXT    NOT NULL UNIQUE CHECK (length(path) > 3),
    added_at_ms INTEGER NOT NULL
) STRICT;
