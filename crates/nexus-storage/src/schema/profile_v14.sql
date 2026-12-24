-- Version 14 (ADR-0025) : routines, des demandes faites à heure fixe.
CREATE TABLE routines (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    text             TEXT    NOT NULL CHECK (length(trim(text)) > 0 AND length(text) <= 500),
    -- Un bit par jour, lundi au bit 0.
    days             INTEGER NOT NULL CHECK (days BETWEEN 1 AND 127),
    minute           INTEGER NOT NULL CHECK (minute BETWEEN 0 AND 1439),
    -- Plafond de dépense d'une exécution, de 0,05 à 1 $.
    cap_micros       INTEGER NOT NULL CHECK (cap_micros BETWEEN 50000 AND 1000000),
    active           INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    -- Une échéance jusqu'à cet instant est faite, écartée ou antérieure à la routine.
    handled_until_ms INTEGER NOT NULL
) STRICT;

-- Une routine s'exécute dans une conversation à part : une seule ouverte de chaque sorte.
ALTER TABLE conversations ADD COLUMN routine INTEGER NOT NULL DEFAULT 0 CHECK (routine IN (0, 1));
DROP INDEX conversations_single_open;
CREATE UNIQUE INDEX conversations_single_open
    ON conversations (routine) WHERE archived_at_ms IS NULL;
DROP TRIGGER conversations_archive_only;
CREATE TRIGGER conversations_archive_only BEFORE UPDATE ON conversations
WHEN OLD.archived_at_ms IS NOT NULL OR NEW.archived_at_ms IS NULL
  OR NEW.id IS NOT OLD.id OR NEW.opened_at_ms IS NOT OLD.opened_at_ms
  OR NEW.routine IS NOT OLD.routine
BEGIN SELECT RAISE(ABORT, 'conversation : seul l''archivage est permis'); END;
