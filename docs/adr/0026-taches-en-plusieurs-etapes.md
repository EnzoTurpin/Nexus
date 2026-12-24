# ADR-0026 : Tâches en plusieurs étapes

**Date** : 2026-12-24  
**Statut** : Proposé

## Contexte

Une demande comme « range mes téléchargements et fais-moi un résumé » enchaîne beaucoup d'actions. La personne
ne voyait que l'action en cours, sans savoir ce qui restait. Un tour s'arrêtait aussi après 10 séries
d'appels, trop peu pour une telle demande (ADR-0005, amendement du 2026-12-18).

## Décision

- **D1. Un plan visible.** Pour au moins trois étapes d'action, Claude écrit son plan avec `update_plan` et le
  tient à jour. NEXUS le montre sous la conversation, avec l'état de chaque étape, jusqu'au message suivant.
- **D2. Un plan n'autorise rien.** Il n'a aucun effet et ne demande pas d'accord. Chaque action garde ses règles :
  capacité, risque, confirmation et prudence après un contenu extérieur.
- **D3. Un tour plus long, mais borné.** Avec un plan, un tour va jusqu'à 30 séries d'appels au lieu de 10. Il
  s'arrête aussi après 0,50 $ dépensés depuis le début du plan ; NEXUS le dit, et la personne lui demande de
  continuer si elle le veut. Le plafond d'une routine (ADR-0025) s'applique en plus.
  Les recherches web comptent et s'arrêtent au même plafond. Une tâche au clavier et à la souris compte aussi,
  mais garde son propre plafond, que la personne peut prolonger (ADR-0023).
- **D4. Pas de trace.** Le plan n'est ni enregistré à part, ni journalisé : il cite la demande.
- **D5. Un seul modèle.** Confier une étape à un modèle moins cher est reporté. L'étape repartirait sans le cache
  de la conversation ni son contexte, et il faut d'abord mesurer des tâches réelles.

## Conséquences

- La personne voit où en est NEXUS et peut l'arrêter au bon moment.
- Une tâche longue peut coûter jusqu'à 0,50 $, plus sa dernière réponse, sans nouvelle question.
- L'ajout de l'outil change la configuration : la conversation en cours est résumée une fois au premier message
  (ADR-0011).
