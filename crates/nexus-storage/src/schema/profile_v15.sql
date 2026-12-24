-- Version 15 (ADR-0027) : provenance d'un souvenir. Vide pour ceux d'avant cette version.
ALTER TABLE memories ADD COLUMN writer TEXT CHECK (writer IN ('conversation', 'routine', 'user'));
-- Ce que la conversation avait reçu de l'extérieur quand NEXUS a écrit le souvenir.
ALTER TABLE memories ADD COLUMN after_file INTEGER NOT NULL DEFAULT 0 CHECK (after_file IN (0, 1));
ALTER TABLE memories ADD COLUMN after_web INTEGER NOT NULL DEFAULT 0 CHECK (after_web IN (0, 1));
ALTER TABLE memories ADD COLUMN after_screen INTEGER NOT NULL DEFAULT 0
    CHECK (after_screen IN (0, 1));
