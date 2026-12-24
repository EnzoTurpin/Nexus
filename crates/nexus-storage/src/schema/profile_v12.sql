-- Version 12 (ADR-0023, D3) : applications où le profil laisse NEXUS agir au clavier et à la souris.
-- Aucune au départ.
CREATE TABLE controlled_apps (
    app_id      TEXT    PRIMARY KEY CHECK (length(app_id) > 0),
    name        TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    added_at_ms INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
