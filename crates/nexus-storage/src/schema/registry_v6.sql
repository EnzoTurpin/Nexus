-- Version 6 (ADR-0020) : NEXUS lit ses réponses aux messages dictés, avec la voix choisie.
ALTER TABLE profiles ADD COLUMN speech_enabled INTEGER NOT NULL DEFAULT 1
    CHECK (speech_enabled IN (0, 1));
ALTER TABLE profiles ADD COLUMN speech_voice INTEGER NOT NULL DEFAULT 9
    CHECK (speech_voice BETWEEN 0 AND 9);
