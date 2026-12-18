# ADR-0002 : SDK Rust officiel et boucle d'agent manuelle

**Date** : 2026-12-16  
**Statut** : Accepté

## Contexte

Le cerveau de NEXUS est l'API Claude. Anthropic publie un SDK Rust officiel, `anthropic`, dont la
version 0.1.0 est sortie le 16/12/2026 : c'est une bêta, et des changements cassants sont à prévoir.
Contrairement aux SDK Python ou TypeScript, il ne propose pas d'exécuteur d'outils automatique.
NEXUS doit de toute façon garder la main entre deux appels d'outils pour appliquer sa politique
de sécurité et demander des confirmations.

## Décision

- Utiliser le SDK officiel `anthropic`, épinglé en version exacte (`=0.1.0`), avec
  `default-features = false` et la seule feature `rustls` ; `test-util` en dépendance de
  développement pour simuler l'API dans les tests.
- Écrire la boucle d'agent à la main : appel, examen de `stop_reason`, politique, confirmation,
  exécution, renvoi des résultats.
- Cantonner le SDK à la crate `nexus-agent` : aucune autre crate ne manipule ses types.
- TLS : rustls avec aws-lc. Sous MSVC, aws-lc demande NASM, ou la variable
  `AWS_LC_SYS_PREBUILT_NASM=1` (à poser dans `.cargo/config.toml` en phase 1). Plan B : la feature
  `native-tls` (SChannel).

## Conséquences

- Chaque montée de version du SDK ne touche qu'une crate.
- La boucle manuelle donne un contrôle complet (confirmations, annulation, journal d'audit), au
  prix de plus de code à tester.
- La version exacte bloque les mises à jour automatiques : elles se font à la main, en lisant le
  CHANGELOG du SDK.

## Amendement du 2026-12-17

- Le SDK est épinglé en `=0.2.0`, sortie le même jour que la 0.1.0. Ses changements cassants
  (télémétrie, détail des erreurs, en-têtes beta obsolètes) ne touchent pas NEXUS.
- Depuis la 0.2.0, le texte d'une erreur de l'API et une erreur de décodage peuvent citer la
  réponse : `nexus-agent` les convertit en variantes sans texte et ne les journalise jamais.
- Le SDK garde la clé dans une simple `String`, non effacée de la mémoire, et
  `Client::api_key()` la rend. `nexus-agent` la reçoit en `SecretString`, ne lit aucune
  variable d'environnement et ne garde pas le client hors de la crate.
- `AWS_LC_SYS_PREBUILT_NASM=1` est posée dans `.cargo/config.toml` : le build utilise les objets
  assembleur précompilés livrés dans la crate `aws-lc-sys`, que la somme de contrôle de crates.io
  et `Cargo.lock` garantissent. La pile TLS apporte la licence ISC, ajoutée à `deny.toml`.
- Le module de simulation du SDK (`test-util`) couvre les réponses en continu : les tests de
  l'agent tournent sans réseau, sans trait d'abstraction du client.
