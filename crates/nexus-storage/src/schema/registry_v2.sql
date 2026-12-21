-- Registre des profils, version 2 (ADR-0016, D4) : index des rappels en attente. Il ne garde que
-- le profil, l'identifiant du rappel et son instant, jamais son texte ; la base du profil fait foi.
CREATE TABLE reminder_alarms (
    profile_id  TEXT    NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    reminder_id INTEGER NOT NULL CHECK (reminder_id > 0),
    due_at_ms   INTEGER NOT NULL,
    PRIMARY KEY (profile_id, reminder_id)
) STRICT;
CREATE INDEX reminder_alarms_due ON reminder_alarms (due_at_ms);
