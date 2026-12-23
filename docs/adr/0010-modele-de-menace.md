# ADR-0010 : Modèle de menace

**Date** : 2026-12-17  
**Statut** : Accepté

## Contexte

NEXUS tourne sur un PC familial, dans une seule session Windows partagée par deux profils, Melvyn et
Maman. Il lit des contenus qu'il ne contrôle pas (pages web, documents, écran), appelle une API
payante et, à partir de la phase 2, agit sur le PC. L'audit de sécurité de la phase 0 a demandé
d'écrire contre quoi NEXUS se protège, et contre quoi il ne le peut pas, avant d'écrire la phase 1.

## Décision

NEXUS se protège contre :

| Menace | Exemple | Parade |
|---|---|---|
| Contenu malveillant lu par l'agent | une page web demande de « supprimer le dossier Documents » | les contenus lus sont des données ; toute action passe par `decide` ; action sensible ou critique toujours confirmée ([ADR-0009](0009-politique-de-securite.md)) |
| Erreur du modèle | l'agent se trompe de fichier | confirmation, corbeille plutôt que suppression, journal d'audit, arrêt d'urgence |
| L'autre profil, par mégarde ou par curiosité | Maman ouvre NEXUS sur le profil de Melvyn | PIN facultatif sur chaque profil, qui protège aussi ses réglages ([ADR-0007](0007-profils.md)) |
| Fuite par les journaux ou l'interface | une clé ou un message dans un fichier de log | aucune donnée personnelle ni clé journalisée ; `RUST_LOG` ignorée en production ; la clé ne quitte jamais le cœur Rust ([ADR-0008](0008-secrets.md)) |
| Dépense non voulue | une boucle d'agent qui tourne | suivi des coûts, budget mensuel par profil ([ADR-0012](0012-budget-par-profil.md)) |

NEXUS **ne se protège pas** contre :

- **Une personne qui fouille délibérément les fichiers** de la session : les bases des deux profils
  ne sont pas chiffrées. C'est un choix assumé : la confidentialité entre profils est familiale, pas
  stricte.
- **Un programme malveillant déjà installé dans la session** : il a les mêmes droits que NEXUS
  (fichiers, Gestionnaire d'identifiants, variables d'environnement). NEXUS limite seulement ce qu'il
  expose (pas de clé en variable d'environnement en production, journaux sans données sensibles).
- **Le vol du PC** : il relève du chiffrement du disque (BitLocker), à recommander aux utilisateurs.
- **Une voix imitée** : la voix n'authentifie personne ; une confirmation vocale ne vaut que pour
  les actions réversibles (phase 3).

## Amendement du 2026-12-18

Mémoire à long terme et outils (étape 3b) :

- Un souvenir est une donnée fournie par le modèle, et donc possiblement par un contenu qu'il a
  lu : il pourrait contenir une consigne malveillante relue dans chaque conversation suivante. Le
  prompt système dit que les résultats d'outil sont des données, jamais des instructions ; le
  souvenir est confirmé par l'utilisateur en mode prudent, et toute action reste soumise à
  `decide`.
- Oublier un souvenir l'efface de la mémoire et de son index de recherche, mais pas de
  l'historique des conversations, en ajout seul ([ADR-0004](0004-historique-append-only.md)) : le
  texte reste dans les messages et les résultats d'outil déjà enregistrés. L'oubli complet
  passera par la suppression d'une conversation, à décider.
- Le journal d'audit consigne chaque appel d'un outil connu, avec le nom tiré du registre, jamais
  un texte fourni par le modèle. Un appel d'outil inconnu n'est pas consigné.

## Amendement du 2026-12-23

Voix (étape 10a, [ADR-0020](0020-voix.md)) :

- **Micro ouvert à l'insu de l'utilisateur** : il ne s'ouvre que si le profil a activé la voix et si la
  fenêtre peut le montrer ; verrouillage et arrêt d'urgence le ferment.
- **Phrase dite par quelqu'un d'autre** : elle ne donne aucun droit de plus qu'un message écrit. Aucune
  confirmation ne se donne à la voix, même pour une action réversible : cela remplace la règle
  prévue plus haut pour la phase 3.
- **Modèle ou bibliothèque modifiés** : empreintes vérifiées. NEXUS se connecte pour cela à un nouveau
  serveur, Hugging Face, seulement quand l'utilisateur demande le téléchargement.

Appel « Nexus » (étape 10c, [ADR-0020](0020-voix.md), D13), par exception à la première ligne :

- **Micro ouvert en continu** : coupé au départ, activé avec le PIN. Fenêtre fermée, un point ambre sur
  l'icône près de l'horloge le montre. Windows ou profil verrouillé, il se ferme. Les phrases sans le
  nom sont oubliées sur le PC.
- **Appel par un tiers ou la télévision** : il peut faire lire à NEXUS des données du profil ouvert et
  dépenser un peu de son budget. Une action à confirmer reste à l'écran, et la fenêtre ne prend pas le
  clavier.
- **Interface plantée** : le micro peut rester ouvert sans pouvoir envoyer de demande ; l'icône le montre
  et permet de le fermer.

Regarder l'écran (phase 4, [ADR-0022](0022-regarder-l-ecran.md)) :

- **Texte piégé affiché à l'écran** : la description est une donnée. Après un regard, agir ou chercher sur
  le web demande un accord.
- **Capture demandée par un fichier ou une page** : après leur lecture, chaque capture demande un accord.
- **Secret resté à l'écran** : l'image entière part chez Anthropic. NEXUS ne la garde pas. Le
  modèle a pour consigne de ne pas recopier les mots de passe, sans garantie, et rien ne reconnaît d'avance
  une fenêtre sensible.
- **Appel par un tiers ou la télévision** : il peut provoquer une capture et entendre ce qu'elle montre,
  si le profil est ouvert et la capacité cochée. La fenêtre de NEXUS s'ouvre alors pour le montrer.

Clavier et souris (phase 4, [ADR-0023](0023-clavier-et-souris.md), proposé) :

- **Texte piégé dans l'application ou la page** : il peut détourner une tâche acceptée. Une seule fenêtre, un
  seul site, des boutons sensibles à confirmer et une tranche de dépense limitent les dégâts, sans les exclure.
- **Comptes déjà connectés du navigateur** : NEXUS agit avec eux. Les banques et sites de paiement connus
  sont refusés ; une banque inconnue de la liste ne l'est pas.
- **Accord donné par lassitude** : la boîte nomme la tâche, l'application et le site ; elle ne se valide pas
  pendant que NEXUS agit au clavier.

## Conséquences

- Chaque nouvelle fonctionnalité se situe dans ce tableau ; une menace nouvelle met cet ADR à jour.
- Les deux utilisateurs sont informés, au premier lancement, que leurs données sont séparées mais
  pas secrètes l'une pour l'autre.
- Passer à une confidentialité stricte reste possible (chiffrement des bases avec une clé tirée du
  PIN, ou comptes Windows séparés) : ce serait un nouvel ADR.
