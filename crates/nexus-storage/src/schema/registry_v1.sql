-- Registre des profils (ADR-0013), version 1.
-- Table modifiable : les réglages et le PIN changent.
CREATE TABLE profiles (
    id                    TEXT    PRIMARY KEY NOT NULL CHECK (length(id) BETWEEN 1 AND 32),
    display_name          TEXT    NOT NULL CHECK (length(display_name) BETWEEN 1 AND 40),
    autonomy              TEXT    NOT NULL CHECK (autonomy IN ('cautious', 'free')),
    capabilities          INTEGER NOT NULL CHECK (capabilities BETWEEN 0 AND 127),
    monthly_budget_micros INTEGER CHECK (monthly_budget_micros >= 0),
    pin_hash              TEXT    CHECK (pin_hash LIKE '$argon2id$%'),
    pin_failures          INTEGER NOT NULL DEFAULT 0 CHECK (pin_failures >= 0),
    pin_last_failure_ms   INTEGER,
    created_at_ms         INTEGER NOT NULL,
    CHECK ((pin_failures = 0) = (pin_last_failure_ms IS NULL)),
    CHECK (pin_hash IS NOT NULL OR pin_failures = 0)
) STRICT;

-- Réinitialisations du PIN depuis un autre profil (ADR-0013), en ajout seul.
CREATE TABLE pin_resets (
    id         INTEGER PRIMARY KEY,
    profile_id TEXT    NOT NULL REFERENCES profiles (id),
    reset_by   TEXT    NOT NULL REFERENCES profiles (id),
    at_ms      INTEGER NOT NULL
) STRICT;
CREATE INDEX pin_resets_by_profile ON pin_resets (profile_id);
CREATE TRIGGER pin_resets_no_update BEFORE UPDATE ON pin_resets
BEGIN SELECT RAISE(ABORT, 'réinitialisations en ajout seul'); END;
CREATE TRIGGER pin_resets_no_delete BEFORE DELETE ON pin_resets
BEGIN SELECT RAISE(ABORT, 'réinitialisations en ajout seul'); END;
