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
