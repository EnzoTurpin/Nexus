-- Version 7 (ADR-0017, D1 révisée) : NEXUS ouvre toutes les applications proposées, sauf celles
-- que le profil bloque. La liste des applications autorisées, jamais utilisée, disparaît.
DROP TABLE allowed_apps;
CREATE TABLE blocked_apps (
    app_id      TEXT    PRIMARY KEY CHECK (length(app_id) > 0),
    name        TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    added_at_ms INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- Une action hors de la base (ouvrir une application) consigne son intention, « started », avant
-- d'agir, puis son issue. SQLite ne modifie pas une contrainte : la table est recopiée telle quelle.
CREATE TABLE audit_log_v7 (
    id            INTEGER PRIMARY KEY,
    at_ms         INTEGER NOT NULL,
    tool          TEXT    NOT NULL CHECK (length(tool) BETWEEN 1 AND 128),
    capability    INTEGER NOT NULL CHECK (capability BETWEEN 0 AND 6),
    risk          TEXT    NOT NULL CHECK (risk IN ('read', 'reversible', 'sensitive', 'critical')),
    decision      TEXT    NOT NULL CHECK (decision IN ('allow', 'confirm', 'deny')),
    user_response TEXT    CHECK (user_response IN ('approved', 'rejected')),
    outcome       TEXT    NOT NULL
                  CHECK (outcome IN ('started', 'succeeded', 'failed', 'cancelled', 'not_run')),
    call_id       TEXT    CHECK (call_id IS NULL OR length(call_id) BETWEEN 1 AND 128),
    CHECK (user_response IS NULL OR decision = 'confirm'),
    CHECK (decision <> 'deny' OR outcome = 'not_run'),
    CHECK (decision <> 'confirm' OR outcome = 'not_run' OR user_response IS 'approved'
           OR (outcome = 'cancelled' AND user_response IS NULL))
) STRICT;
INSERT INTO audit_log_v7 (id, at_ms, tool, capability, risk, decision, user_response, outcome, call_id)
    SELECT id, at_ms, tool, capability, risk, decision, user_response, outcome, call_id
    FROM audit_log;
DROP TABLE audit_log;
ALTER TABLE audit_log_v7 RENAME TO audit_log;
CREATE INDEX audit_log_call_id ON audit_log (call_id) WHERE call_id IS NOT NULL;
CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit en ajout seul'); END;
CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit en ajout seul'); END;
