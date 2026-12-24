# ADR-0025 : Routines

**Date** : 2026-12-24  
**Statut** : Proposé

## Contexte

« Chaque matin, résume ma journée » : NEXUS doit pouvoir répondre sans qu'on lui parle. Il agit alors sans
personne devant l'écran, et dépense de l'argent. Le principe est accepté depuis le 2026-12-24 : une routine
peut dépenser sans demander, sous un plafond bas qui lui est propre. Cet ADR en fixe les détails.

## Décision

- **D1. Création par la personne seulement.** Une routine s'ajoute dans les réglages du profil, PIN redemandé.
  Claude n'a aucun outil pour en créer : un contenu piégé ne peut pas programmer une demande. Suspendre,
  reprendre et supprimer se font sans PIN.
- **D2. Contenu.** Un texte de 500 caractères au plus, des jours de la semaine, une heure de Paris et un
  plafond de 0,05 à 1 $ (0,15 $ d'office). Dix routines par profil au plus. Une heure sautée au passage à
  l'heure d'été sonne une heure plus tard.
- **D3. Profil ouvert.** Une routine ne part que si son profil est ouvert : la base d'un profil verrouillé ne se
  lit pas sans son PIN. Plus de cinq minutes après l'heure, elle est manquée : NEXUS le dit à l'ouverture, et
  la personne la lance ou l'ignore. Plusieurs échéances manquées n'en font qu'une.
- **D4. Une seule fois.** L'échéance est prise avant l'exécution. Une panne en cours de route ne la rejoue pas :
  mieux vaut une réponse perdue qu'une action ou une dépense répétée.
- **D5. Conversation à part.** Une routine part d'une conversation vide : relire celle du profil coûterait à
  chaque fois. Sa réponse est ensuite recopiée dans la conversation du profil, avec la marque des contenus
  extérieurs lus (ADR-0018, D6), pour qu'on puisse en parler.
- **D6. Droits réduits.** Ni écran, ni clavier, ni souris, même si le profil les permet. L'autonomie est
  toujours « Prudent » : toute modification demande un accord, la fenêtre se montre alors, et sans réponse
  l'action est refusée.
- **D7. Plafonds.** Le budget du mois s'applique d'abord. Le plafond de la routine est vérifié avant chaque
  requête, celles du web comprises, et avant d'agir. Une seule requête peut donc le dépasser. Il compte les
  dépenses dans leur ordre d'écriture : une horloge qui recule ne cache rien.
- **D8. Restauration.** Une sauvegarde restaurée (ADR-0024, D7) rend les routines suspendues : la personne
  reprend celles qu'elle veut.
- **D9. Discrétion.** La notification de fin dit qu'une routine est prête ou s'est arrêtée, jamais son texte ni sa
  réponse. Rien n'est lu à voix haute.
- **D10. Une fin toujours écrite.** Refus, plafond, budget épuisé ou erreur : la conversation du profil garde la
  demande, ce qui a été répondu et la raison de l'arrêt. Sans clé d'API, l'échéance n'est pas prise.

## Conséquences

- Un résumé du matin attend la personne si elle laisse son profil ouvert ; sinon, il se lance d'un clic.
- La base du profil passe à la version 14 : table `routines`, et conversations marquées d'une routine.
- Un profil laissé ouvert dépense au plus la somme des plafonds de ses routines, plus un léger dépassement.
- Une routine ne sait rien de la conversation en cours : son texte doit se suffire à lui-même.
- Après une page web, une nouvelle recherche reste permise sans accord, comme dans une conversation
  (ADR-0019, D3), alors que personne ne regarde. Seuls les fichiers, eux, font redemander un accord.
