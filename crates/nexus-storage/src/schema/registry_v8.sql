-- Version 8 (ADR-0024) : dossier choisi pour la seconde copie des sauvegardes, ou rien.
ALTER TABLE app_state ADD COLUMN backup_folder TEXT CHECK (backup_folder <> '');
