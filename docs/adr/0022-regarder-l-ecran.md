# ADR-0022 : Regarder l'écran

**Date** : 2026-12-23  
**Statut** : Accepté

## Contexte

La phase 4 donne à NEXUS la vue de l'écran, puis le clavier et la souris. L'utilisateur a accepté le
2026-12-23 de commencer par la vue seule : il demande « c'est quoi cette erreur à l'écran ? », NEXUS prend
une image, répond, et ne touche à rien. Agir sur le PC fera l'objet d'un autre ADR, après essai.

Deux contraintes pèsent sur le choix. L'historique garde chaque message tel qu'il est envoyé et le renvoie
à chaque tour ([ADR-0004](0004-historique-append-only.md)) : une image y resterait dans la base du profil et
se paierait à chaque message. Et une capture montre tout ce qui est affiché, y compris ce que l'utilisateur
a oublié là, ou un texte piégé.

## Décision

- **D1. Une requête à part.** L'outil `look_at_screen` prend une image et l'envoie avec une question, dans
  une requête séparée, comme les recherches sur le web ([ADR-0019](0019-recherche-web.md), D1). La
  conversation reçoit la réponse écrite. L'image n'est écrite ni dans la base, ni sur le disque, ni dans les
  journaux, et ne repart pas aux tours suivants. Après une erreur du réseau ou de l'API, l'envoi peut être
  retenté.
- **D2. Le modèle principal la lit.** Claude Opus 5.5, avec le repli de l'[ADR-0005](0005-modele-et-effort.md) :
  un code d'erreur mal recopié ne sert à rien.
- **D3. Seulement à la demande.** La description de l'outil réserve son usage à une demande de l'utilisateur,
  dans son dernier message. C'est une consigne donnée au modèle, pas une garantie du code. Le code garantit
  le reste : une seule image par message, échecs compris ; aucune hors d'un message envoyé ; l'interface
  écrit « NEXUS regarde ton écran… », et la fenêtre s'ouvre, sans prendre le clavier, si la demande a été
  dictée ; le journal d'audit note l'envoi avant qu'il parte.
- **D4. Quel écran.** Celui de la fenêtre au premier plan ou, si c'est NEXUS, de la première derrière lui, sans compter
  celles qui restent toujours devant.
  Les fenêtres de NEXUS sont écartées de l'image le temps de la capture : on y voit ce qu'elles cachent. Si
  Windows refuse de les écarter, aucune image n'est prise.
- **D5. Accord.** Regarder ne demande rien dans une conversation ordinaire. Après la lecture d'un fichier ou
  du web, dont un texte piégé pourrait demander une capture, chaque regard demande un accord. Dans l'autre
  sens, l'écran est un contenu extérieur : après un regard, toute action qui change quelque chose demande un
  accord ([ADR-0018](0018-fichiers.md), D6), et chaque recherche ou page web aussi, comme après un fichier. La
  base du profil (v11) garde cette marque.
- **D6. Refus.** Rien n'est pris quand Windows est verrouillé ou assombrit l'écran pour une demande d'élévation,
  ni quand le budget du mois est épuisé. Un verrouillage, un arrêt d'urgence ou un retrait de la capacité
  pendant la capture empêche l'envoi.
- **D7. Secrets affichés.** Les consignes interdisent de recopier un mot de passe, un code, une clé ou un
  numéro de carte ou de compte. C'est une consigne donnée au modèle, pas une garantie. L'image, elle, est
  envoyée entière.
  Reconnaître les fenêtres sensibles à leur titre ferait croire à une protection qu'un onglet de navigateur
  suffit à tromper.
- **D8. Taille et coût.** L'image est réduite à la plus grande taille que l'API lit sans la réduire
  elle-même (2 576 points de long, 4 784 jetons), en PNG pour garder le petit texte lisible. Une image coûte
  1,1 centime de dollar en 1920 × 1080 et 1,9 en 4K, calculé d'après le tarif, plus la réponse écrite. Mesuré
  au premier essai, en 1920 × 1080 : 2,5 centimes pour l'image et sa lecture, 4 pour la question entière. Le
  coût réel compte dans le budget du profil ; il est estimé si la réponse est interrompue.
- **D9. Capacité.** « Regarder l'écran » est décochée au départ, même pour un nouveau profil.

## Conséquences

- Une deuxième question sur la même image demande une nouvelle capture : l'écran a pu changer.
- Les applications qui se protègent des captures (certains gestionnaires de mots de passe, vidéos
  protégées) apparaissent noires ou absentes.
- Une fenêtre toujours visible d'un autre écran n'est pas vue : NEXUS prend un seul écran.
- Une fenêtre de l'autre profil encore ouverte est visible, comme l'accepte l'[ADR-0007](0007-profils.md).
- Nouvelle dépendance directe : la crate `png`, déjà présente par Tauri.
