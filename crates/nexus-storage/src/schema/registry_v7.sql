-- Version 7 (ADR-0020, D13) : appel « Nexus » à la voix, coupé tant que le profil ne l'active pas.
ALTER TABLE profiles ADD COLUMN wake_enabled INTEGER NOT NULL DEFAULT 0
    CHECK (wake_enabled IN (0, 1));
