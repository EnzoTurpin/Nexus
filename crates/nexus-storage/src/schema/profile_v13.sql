-- Sites où NEXUS n'agit jamais au clavier ni à la souris (ADR-0023, D7), en plus des banques qu'il connaît.
CREATE TABLE refused_sites (
    site TEXT PRIMARY KEY CHECK (length(site) BETWEEN 1 AND 253),
    added_at_ms INTEGER NOT NULL
) STRICT;
