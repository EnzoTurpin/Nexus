-- Version 5 (ADR-0020) : le micro reste fermé tant que le profil ne l'a pas activé.
ALTER TABLE profiles ADD COLUMN voice_enabled INTEGER NOT NULL DEFAULT 0
    CHECK (voice_enabled IN (0, 1));
