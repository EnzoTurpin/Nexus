# ADR-0012 : Budget mensuel par profil

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

Les deux profils partagent la même clé d'API, donc le même compte de facturation
([ADR-0008](0008-secrets.md)). Claude Opus 5.5 coûte 4 $ par million de jetons en entrée et 20 $ en
sortie ([ADR-0005](0005-modele-et-effort.md)) ; une conversation longue ou une boucle d'agent peut
coûter cher sans que personne ne s'en aperçoive.

## Décision

- Chaque profil a un budget mensuel en dollars, réglé dans ses paramètres et protégé par son PIN
  ([ADR-0007](0007-profils.md)). Pas de budget tant qu'il n'est pas réglé.
- Le coût de chaque requête est calculé à partir de l'usage renvoyé par l'API (`usage`, jetons
  d'entrée, de cache et de sortie) et des tarifs du modèle, puis enregistré dans la base du profil,
  en insertion seule.
- À 80 % du budget, NEXUS prévient l'utilisateur une fois par mois.
- À 100 %, NEXUS refuse les nouvelles requêtes du profil jusqu'au mois suivant ou à une hausse du
  budget. Un tour déjà commencé va à son terme, pour ne pas laisser d'action à moitié faite.
- Le mois est le mois civil, à l'heure de Paris, lu sur l'horloge injectable de `nexus-core`.
- Les tarifs sont des constantes de `nexus-agent`, mises à jour avec le modèle.

## Conséquences

- Une dépense excessive est arrêtée au niveau du profil, avant la facture.
- Le calcul est une estimation : la facture d'Anthropic fait foi. Un écart vient le plus souvent
  d'un tarif à mettre à jour.
- Le seuil et le passage d'un mois à l'autre se testent sans réseau, avec une horloge fixe.

## Amendement du 2026-12-17

- Le coût se calcule tentative par tentative, à partir de `usage.iterations` : un repli de modèle
  ([ADR-0005](0005-modele-et-effort.md)) ou une compaction ([ADR-0011](0011-conversation-continue-et-compaction.md))
  ajoute une itération que le premier niveau de `usage` ne compte pas. Chaque itération est
  enregistrée au tarif de son propre modèle.
- Tarifs par million de jetons (entrée, écriture du cache 5 min, écriture du cache 1 h, lecture du
  cache, sortie) : Claude Opus 5.5, 4 / 5 / 8 / 0,20 / 20 $ ; Claude Opus 5 et Opus 4.8, 5 / 6,25 /
  10 / 0,50 / 25 $ ; Claude Sonnet 5.5, 2 / 2,5 / 4 / 0,10 / 10 $. Le coût est arrondi au
  micro-dollar supérieur.
- Un modèle sans tarif connu est facturé au tarif connu le plus élevé, avec un avertissement dans
  le journal : le budget n'est jamais sous-estimé.
- NEXUS utilise le cache automatique de 5 minutes. Le cache d'une heure, deux fois plus cher à
  l'écriture, sera mesuré avant d'être adopté.
- Un tour interrompu est facturé d'après la partie déjà reçue : c'est une estimation.

## Amendement du 2026-12-23 (proposé)

- Claude Haiku 5.5 lit les résultats du web ([ADR-0019](0019-recherche-web.md)). Tarifs, dans le même
  ordre : 0,10 / 0,125 / 0,20 / 0,01 / 0,50 $ ; cinq fois plus quand l'entrée d'une requête dépasse
  100 000 jetons, cache compris.
- Une recherche sur le web coûte 0,01 $, enregistrée sur une ligne à part (`web_search`, sans jeton). Une
  recherche interrompue après ses résultats est comptée.
