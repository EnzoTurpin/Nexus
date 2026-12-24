# ADR-0027 : Écran des souvenirs

**Date** : 2026-12-24  
**Statut** : Proposé

## Contexte

NEXUS retient des faits sur le profil, mais la personne ne pouvait les voir qu'en les lui demandant. L'écran
des souvenirs attendait un schéma qui garde leur provenance ([ADR-0015](0015-interface.md), D8). Un souvenir
écrit après la lecture d'une page piégée doit pouvoir se repérer ([ADR-0010](0010-modele-de-menace.md)).

## Décision

- **D1. Provenance.** Chaque souvenir garde qui l'a écrit (NEXUS dans une conversation, NEXUS pendant une
  routine, ou la personne) et ce que la conversation avait déjà reçu de l'extérieur : fichier, page web, écran.
  C'est un indice, pas une preuve : le texte a pu ne rien devoir à cette lecture.
- **D2. Une réécriture par NEXUS garde la marque extérieure.** Corrigé par la personne, le souvenir devient le
  sien et la perd.
  Un texte de NEXUS qui reprend au moins 60 % des mots d'un souvenir marqué hérite aussi de sa marque :
  regrouper des souvenirs ne les blanchit pas. S'il oublie l'original avant d'écrire, la marque se perd.
- **D3. Les anciens souvenirs n'ont pas de provenance.** L'écran le dit, au lieu d'en deviner une, même si NEXUS
  les réécrit ensuite.
- **D4. Dans les réglages du profil, sans PIN redemandé.** Corriger ou oublier ne donne aucun droit et ne
  dépense rien. Le changement est refusé si le souvenir n'est plus celui affiché. Oublier demande une
  confirmation, car rien ne l'annule.
- **D5. Les ressemblances se calculent sur le PC.** Deux souvenirs qui partagent au moins 60 % de leurs mots sont
  réunis. Rien ne part chez Claude et rien n'est fusionné tout seul : la personne choisit. Elle peut aussi
  demander à NEXUS de les regrouper dans la conversation, avec les accords habituels.
- **D6. Pas d'entrée d'audit** pour ces gestes : le journal suit les actions de NEXUS, pas celles de la personne.

## Conséquences

- La base du profil passe en version 15.
- Un souvenir oublié peut rester dans une sauvegarde plus ancienne et dans la conversation où il a été dit.
  L'écran le précise.
- Deux souvenirs de même sens écrits avec d'autres mots ne sont pas repérés.
- Seuls les 1 000 souvenirs les plus récents sont comparés.
