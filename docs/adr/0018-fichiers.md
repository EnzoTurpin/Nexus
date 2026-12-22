# ADR-0018 : Fichiers

**Date** : 2026-12-22  
**Statut** : Proposé

## Contexte

L'étape 8 donne à NEXUS l'accès à des fichiers : retrouver un document, le lire, le ranger. Un
fichier peut contenir un texte piégé ([ADR-0010](0010-modele-de-menace.md)), et une erreur du modèle
peut faire perdre un document. Le contenu lu part vers l'API de Claude.

## Décision

- **D1. Dossiers choisis.** NEXUS ne voit que les dossiers ajoutés par le profil dans ses réglages,
  sous-dossiers compris ; aucun au départ, 20 au plus. Le PIN est redemandé à chaque ajout et à
  chaque retrait, et ne vaut plus si le choix dure plus de 5 minutes. L'interface n'envoie jamais de chemin : le cœur vérifie le PIN, ouvre la fenêtre de
  choix de Windows et contrôle la réponse. La base du profil (v8) garde le chemin réel.
- **D2. Dossiers refusés.** Un disque entier, un partage réseau, les dossiers de Windows, des
  programmes et des données d'applications (dont celles de NEXUS), ainsi que tout dossier qui en
  contient un, comme le dossier de l'utilisateur. Un `AppData` est refusé partout, même dans une
  sauvegarde. Un dossier de configuration (`.ssh`) ne se choisit
  pas non plus. Le chemin est comparé une fois résolu : un raccourci ou une jonction ne contourne pas
  la règle. Ajouter un dossier remplace ses sous-dossiers déjà autorisés : retirer le parent ferme
  tout.
- **D3. Vérification à l'usage.** Un dossier remplacé depuis par un raccourci ne vaut plus. À chaque
  opération (8b et 8c), le chemin visé est résolu de nouveau : il doit rester dans un dossier
  autorisé et passer lui-même le filtre de D2, car un dossier autorisé peut contenir un `.ssh` ou un
  `AppData`.
- **D4. Lecture.** Lister, chercher par nom et lire un fichier texte ne demandent pas d'accord. Les
  fichiers de secrets connus (`.env`, clés, coffres de mots de passe) ne sont pas lus. Le contenu est
  présenté à Claude comme une donnée, jamais comme une consigne.
- **D5. Rangement.** Créer un dossier ou un fichier texte, renommer et déplacer sont « réversibles » ;
  modifier un fichier et le mettre à la corbeille sont « sensibles », donc toujours confirmés. Jamais
  de suppression définitive, ni de fichier écrasé par un déplacement. Créer un programme ou un script
  est refusé.
- **D6. Contenu extérieur.** Dans un tour qui a lu un fichier, toute création ou tout déplacement
  demande un accord, même en mode Libre.
- **D7. Audit.** Comme pour les applications ([ADR-0017](0017-ouverture-applications.md), D5) :
  l'intention, puis l'issue. Ni chemin ni contenu dans les journaux.
- **D8. Dépendance.** `tauri-plugin-dialog`, module officiel de Tauri, ouvre la fenêtre de choix. Il
  est appelé depuis Rust seulement : aucune permission n'est accordée à la fenêtre de NEXUS. Il amène
  `rfd` et `tauri-plugin-fs`, dont aucune commande n'est ouverte non plus.
- **D9. Livraisons.** 8a : dossiers autorisés ; 8b : lecture ; 8c : rangement ; 8d : PDF et Word.

## Conséquences

- La capacité « Fichiers » reste indisponible jusqu'à 8b : 8a ne donne aucun accès.
- Le contenu d'un fichier lu est envoyé à Anthropic et compte dans le budget du profil.
- Le dossier personnel entier (`C:\Users\…`) ne s'ajoute pas : il faut choisir Documents, Images, etc.
- Un dossier autorisé sur une clé USB vaut aussi pour une autre clé montée sous la même lettre avec le
  même dossier : NEXUS ne reconnaît pas le disque.
- Un disque réseau ne s'ajoute pas, même monté sous une lettre.
- Le filtre des secrets est une liste de noms connus : un secret dans un fichier ordinaire d'un
  dossier autorisé peut être lu.
- Une base passée en v8 ne s'ouvre plus avec une version antérieure de NEXUS.
