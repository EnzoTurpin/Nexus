-- Version 5 (ADR-0016, D7) : instant où l'utilisateur a dit avoir vu un rappel manqué. Tant
-- qu'il est vide, NEXUS montre le rappel à l'ouverture du profil.
ALTER TABLE reminders ADD COLUMN seen_at_ms INTEGER;
