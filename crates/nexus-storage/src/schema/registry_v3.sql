-- Registre des profils, version 3 (ADR-0016, D6) : état de chaque sonnerie dans l'index des
-- rappels. L'ordonnanceur note l'intention (« firing ») avant d'appeler Windows, puis l'issue ;
-- la base du profil reprend ces états à son prochain déverrouillage.
ALTER TABLE reminder_alarms ADD COLUMN state TEXT NOT NULL DEFAULT 'pending'
    CHECK (state IN ('pending', 'firing', 'notified', 'missed', 'failed'));
ALTER TABLE reminder_alarms ADD COLUMN settled_at_ms INTEGER;
CREATE INDEX reminder_alarms_pending ON reminder_alarms (state, due_at_ms);
