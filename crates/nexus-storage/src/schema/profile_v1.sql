-- Base d'un profil (ADR-0006), version 1. Instants en millisecondes UTC.

-- Conversations : une seule ouverte ; seul l'archivage (NULL -> valeur, une fois) est permis.
CREATE TABLE conversations (
    id             INTEGER PRIMARY KEY,
    opened_at_ms   INTEGER NOT NULL,
    archived_at_ms INTEGER
) STRICT;
CREATE UNIQUE INDEX conversations_single_open
    ON conversations ((archived_at_ms IS NULL)) WHERE archived_at_ms IS NULL;
CREATE TRIGGER conversations_archive_only BEFORE UPDATE ON conversations
WHEN OLD.archived_at_ms IS NOT NULL OR NEW.archived_at_ms IS NULL
  OR NEW.id IS NOT OLD.id OR NEW.opened_at_ms IS NOT OLD.opened_at_ms
BEGIN SELECT RAISE(ABORT, 'conversation : seul l''archivage est permis'); END;
CREATE TRIGGER conversations_no_delete BEFORE DELETE ON conversations
BEGIN SELECT RAISE(ABORT, 'conversation : suppression interdite'); END;

-- Messages en ajout seul (ADR-0004), blocs de compaction compris (ADR-0011).
CREATE TABLE messages (
    id              INTEGER PRIMARY KEY,
    conversation_id INTEGER NOT NULL REFERENCES conversations (id),
    seq             INTEGER NOT NULL CHECK (seq >= 0),
    kind            TEXT    NOT NULL CHECK (kind IN ('message', 'compaction')),
    role            TEXT    NOT NULL CHECK (role IN ('user', 'assistant', 'system')),
    created_at_ms   INTEGER NOT NULL,
    body            TEXT    NOT NULL CHECK (json_valid(body)),
    search_text     TEXT    NOT NULL,
    first_kept_seq  INTEGER CHECK (first_kept_seq BETWEEN 0 AND seq),
    CHECK ((kind = 'compaction') = (first_kept_seq IS NOT NULL)),
    CHECK (kind = 'message' OR role = 'assistant'),
    UNIQUE (conversation_id, seq)
) STRICT;
CREATE INDEX messages_compactions ON messages (conversation_id, seq) WHERE kind = 'compaction';
CREATE TRIGGER messages_no_update BEFORE UPDATE ON messages
BEGIN SELECT RAISE(ABORT, 'messages en ajout seul'); END;
CREATE TRIGGER messages_no_delete BEFORE DELETE ON messages
BEGIN SELECT RAISE(ABORT, 'messages en ajout seul'); END;
CREATE VIRTUAL TABLE messages_fts USING fts5 (
    search_text, content = 'messages', content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER messages_fts_insert AFTER INSERT ON messages BEGIN
    INSERT INTO messages_fts (rowid, search_text) VALUES (NEW.id, NEW.search_text);
END;

-- Configuration figée (system + tools), en vigueur à partir de starts_at_seq.
CREATE TABLE configurations (
    id              INTEGER PRIMARY KEY,
    conversation_id INTEGER NOT NULL REFERENCES conversations (id),
    starts_at_seq   INTEGER NOT NULL CHECK (starts_at_seq >= 0),
    created_at_ms   INTEGER NOT NULL,
    system          TEXT    NOT NULL CHECK (json_valid(system)),
    tools           TEXT    NOT NULL CHECK (json_valid(tools)),
    UNIQUE (conversation_id, starts_at_seq)
) STRICT;
CREATE TRIGGER configurations_no_update BEFORE UPDATE ON configurations
BEGIN SELECT RAISE(ABORT, 'configurations en ajout seul'); END;
CREATE TRIGGER configurations_no_delete BEFORE DELETE ON configurations
BEGIN SELECT RAISE(ABORT, 'configurations en ajout seul'); END;

-- Mémoire à long terme : modifiable ; oublier = suppression réelle.
CREATE TABLE memories (
    id            INTEGER PRIMARY KEY,
    content       TEXT    NOT NULL CHECK (length(trim(content)) > 0),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
) STRICT;
CREATE VIRTUAL TABLE memories_fts USING fts5 (
    content, content = 'memories', content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER memories_fts_insert AFTER INSERT ON memories BEGIN
    INSERT INTO memories_fts (rowid, content) VALUES (NEW.id, NEW.content);
END;
CREATE TRIGGER memories_fts_delete AFTER DELETE ON memories BEGIN
    INSERT INTO memories_fts (memories_fts, rowid, content) VALUES ('delete', OLD.id, OLD.content);
END;
CREATE TRIGGER memories_fts_update AFTER UPDATE ON memories BEGIN
    INSERT INTO memories_fts (memories_fts, rowid, content) VALUES ('delete', OLD.id, OLD.content);
    INSERT INTO memories_fts (rowid, content) VALUES (NEW.id, NEW.content);
END;

-- Journal d'audit (ADR-0009), en ajout seul.
CREATE TABLE audit_log (
    id            INTEGER PRIMARY KEY,
    at_ms         INTEGER NOT NULL,
    tool          TEXT    NOT NULL CHECK (length(tool) BETWEEN 1 AND 128),
    capability    INTEGER NOT NULL CHECK (capability BETWEEN 0 AND 6),
    risk          TEXT    NOT NULL CHECK (risk IN ('read', 'reversible', 'sensitive', 'critical')),
    decision      TEXT    NOT NULL CHECK (decision IN ('allow', 'confirm', 'deny')),
    user_response TEXT    CHECK (user_response IN ('approved', 'rejected')),
    outcome       TEXT    NOT NULL CHECK (outcome IN ('succeeded', 'failed', 'cancelled', 'not_run')),
    -- Identifiant de l'appel donné par l'API ; absent pour une action hors appel d'outil.
    call_id       TEXT    CHECK (call_id IS NULL OR length(call_id) BETWEEN 1 AND 128),
    CHECK (user_response IS NULL OR decision = 'confirm'),
    CHECK (decision <> 'deny' OR outcome = 'not_run'),
    -- Une action confirmée ne s'exécute qu'approuvée ; l'arrêt d'urgence pendant la question
    -- l'annule sans réponse.
    -- `IS` et non `=` : une réponse absente (NULL) ne doit pas valider la contrainte.
    CHECK (decision <> 'confirm' OR outcome = 'not_run' OR user_response IS 'approved'
           OR (outcome = 'cancelled' AND user_response IS NULL))
) STRICT;
CREATE INDEX audit_log_call_id ON audit_log (call_id) WHERE call_id IS NOT NULL;
CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit en ajout seul'); END;
CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'audit en ajout seul'); END;

-- Consommation (ADR-0012), en ajout seul ; billing_month = AAAAMM à l'heure de Paris.
CREATE TABLE usage (
    id                 INTEGER PRIMARY KEY,
    at_ms              INTEGER NOT NULL,
    billing_month      INTEGER NOT NULL CHECK (billing_month % 100 BETWEEN 1 AND 12),
    model              TEXT    NOT NULL CHECK (length(model) BETWEEN 1 AND 128),
    input_tokens       INTEGER NOT NULL CHECK (input_tokens >= 0),
    cache_write_tokens INTEGER NOT NULL CHECK (cache_write_tokens >= 0),
    cache_read_tokens  INTEGER NOT NULL CHECK (cache_read_tokens >= 0),
    output_tokens      INTEGER NOT NULL CHECK (output_tokens >= 0),
    cost_micros        INTEGER NOT NULL CHECK (cost_micros >= 0)
) STRICT;
CREATE INDEX usage_by_month ON usage (billing_month, cost_micros);
CREATE TRIGGER usage_no_update BEFORE UPDATE ON usage
BEGIN SELECT RAISE(ABORT, 'consommation en ajout seul'); END;
CREATE TRIGGER usage_no_delete BEFORE DELETE ON usage
BEGIN SELECT RAISE(ABORT, 'consommation en ajout seul'); END;

-- Alerte des 80 % : au plus une par mois de facturation (ADR-0012).
CREATE TABLE budget_alerts (
    billing_month INTEGER PRIMARY KEY CHECK (billing_month % 100 BETWEEN 1 AND 12),
    sent_at_ms    INTEGER NOT NULL
) STRICT;
CREATE TRIGGER budget_alerts_no_update BEFORE UPDATE ON budget_alerts
BEGIN SELECT RAISE(ABORT, 'alertes en ajout seul'); END;
CREATE TRIGGER budget_alerts_no_delete BEFORE DELETE ON budget_alerts
BEGIN SELECT RAISE(ABORT, 'alertes en ajout seul'); END;
