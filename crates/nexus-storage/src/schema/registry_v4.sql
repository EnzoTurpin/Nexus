-- Version 4 (ADR-0016) : état de l'application commun aux profils, sur une seule ligne.
CREATE TABLE app_state (
    id                        INTEGER PRIMARY KEY CHECK (id = 1),
    -- Le démarrage avec Windows n'est activé d'office qu'une fois : ensuite, Windows fait foi.
    autostart_default_applied INTEGER NOT NULL DEFAULT 0
                                      CHECK (autostart_default_applied IN (0, 1))
) STRICT;
INSERT INTO app_state (id) VALUES (1);
