-- Version 8 (ADR-0024) : sauvegardes.
-- Dossier choisi pour la seconde copie, ou rien.
ALTER TABLE app_state ADD COLUMN backup_folder TEXT CHECK (backup_folder <> '');
-- Nom de cette installation dans ce dossier : deux PC, ou NEXUS réinstallé, n'y mélangent rien.
ALTER TABLE app_state ADD COLUMN installation TEXT NOT NULL DEFAULT '';
UPDATE app_state SET installation = lower(hex(randomblob(8)));
