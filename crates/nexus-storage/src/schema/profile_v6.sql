-- Version 6 (ADR-0017) : applications que le profil autorise NEXUS à ouvrir. Le nom est celui que
-- Windows donnait au moment du choix : il reste lisible si l'application est désinstallée.
CREATE TABLE allowed_apps (
    app_id      TEXT    PRIMARY KEY CHECK (length(app_id) > 0),
    name        TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    added_at_ms INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
