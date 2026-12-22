# ADR-0018 : Fichiers

**Date** : 2026-12-22  
**Statut** : Accepté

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
  `AppData`. Une jonction ou un lien n'est ni listé ni suivi.
- **D4. Lecture.** Lister, chercher par nom et lire un fichier texte ne demandent pas d'accord. Les
  fichiers de secrets connus (`.env`, clés, coffres de mots de passe) ne sont pas lus : seules les
  extensions de texte d'une liste le sont, sauf si le nom du fichier ou d'un de ses dossiers annonce
  des mots de passe ou des clés. Un fichier est limité à 5 Mo, une lecture à 20 000 caractères et un
  message à 5 lectures. Les caractères invisibles sont retirés. Le contenu est présenté à Claude comme
  une donnée, jamais comme une consigne. Claude voit des chemins qui partent du nom du dossier
  autorisé et de son numéro, qui ne change jamais (`Documents#1/…`), pas le chemin complet. La
  capacité « Lire et ranger des fichiers » est décochée, même pour un nouveau profil.
- **D5. Rangement.** Créer un dossier ou un fichier texte, renommer et déplacer sont « réversibles » ;
  modifier un fichier et le mettre à la corbeille sont « sensibles », donc toujours confirmés. Jamais
  de suppression définitive, ni de fichier écrasé par un déplacement. Créer un programme ou un script
  est refusé : seuls des textes d'une liste d'extensions se créent et se modifient, et un fichier
  déplacé garde la sienne. La demande d'accord montre le chemin complet et le texte écrit, en entier
  (8 000 caractères au plus). Par message, chaque outil de création ou de déplacement sert 20 fois au plus, la
  modification et la corbeille 10 fois chacune. Un fichier de secrets connu n'est ni modifié, ni
  déplacé, ni jeté, et un dossier qui en contient un non plus : son contenu est parcouru, éléments
  cachés compris, et refusé au-delà de 20 000 éléments. Les fichiers qu'un outil de développement
  exécute (`package.json`…) ne se créent pas.
- **D5 bis. Protections.** Le chemin est vérifié une seconde fois juste avant d'agir, pendant que les
  dossiers concernés sont tenus ouverts : aucun programme ne peut les renommer ni les supprimer entre-temps. Un
  fichier lu ou modifié est vérifié une fois ouvert (chemin réel, un seul nom sur le disque). Le
  déplacement est demandé à Windows sans droit d'écraser, et la mise à la corbeille s'annule si
  Windows annonce qu'il supprimerait l'élément pour de bon ; s'il le fait quand même, NEXUS le dit.
  L'élément déplacé ou jeté doit avoir gardé les dates et la taille qu'il avait au moment de la
  demande. L'arrêt d'urgence attend la fin d'un changement déjà commencé, pour en consigner l'issue.
- **D6. Contenu extérieur.** Dans une conversation qui a lu un fichier, la suite se décide comme en mode
  Prudent, jusqu'à une nouvelle conversation : toute action qui change quelque chose (création, déplacement, souvenir, ouverture d'une
  application) demande un accord, même en mode Libre. Lister et chercher ne le déclenchent pas.
  La base du profil (v9) garde cette marque : elle survit à un résumé de la conversation et à un
  redémarrage.
- **D7. Audit.** Comme pour les applications ([ADR-0017](0017-ouverture-applications.md), D5),
  l'intention puis l'issue pour ce qui modifie le disque (8c) ; une lecture n'a qu'une entrée, son
  issue. Ni chemin ni contenu dans les journaux.
- **D8. Dépendance.** `tauri-plugin-dialog`, module officiel de Tauri, ouvre la fenêtre de choix. Il
  est appelé depuis Rust seulement : aucune permission n'est accordée à la fenêtre de NEXUS. Il amène
  `rfd` et `tauri-plugin-fs`, dont aucune commande n'est ouverte non plus.
- **D9. Livraisons.** 8a : dossiers autorisés ; 8b : lecture ; 8c : rangement ; 8d : PDF et Word.
- **D10. PDF et Word.** NEXUS lit aussi le texte des `.pdf` et des `.docx`, 20 Mo au plus, sans jamais
  les modifier ; images, macros et liens ne sont pas ouverts. Les règles de D3, D4 et D6 s'appliquent.
  Un document peut être fabriqué pour exploiter son lecteur : NEXUS se relance donc lui-même dans un
  processus à part, qui reçoit le document déjà lu et rend son texte. Windows borne ce processus
  (512 Mo de mémoire, 10 secondes, aucun autre programme lancé) et l'arrête avec NEXUS ou à l'arrêt
  d'urgence ; il ne reçoit ni chemin ni clé. S'il plante, NEXUS dit que le document est illisible. Un
  document protégé par un mot de passe, ou sans texte (pages scannées), est annoncé comme tel.
- **D11. Bibliothèques.** `hayro-interpret` pour les PDF, `zip` et `quick-xml` pour Word, toutes en
  Rust, avec quelques parties `unsafe` dans leurs propres dépendances. Sur environ 16 000 PDF abîmés au hasard et 5 PDF piégés, `hayro` n'a pas planté ;
  `pdf-extract` a planté 268 fois sur 18 000, et un PDF piégé arrêtait le programme. `mupdf` est écarté
  pour sa licence, `pdfium-render` parce qu'il faut livrer un moteur en C++, `pdf_oxide` pour ses
  190 dépendances. `zip` est pris sans chiffrement, et rien n'est extrait sur le disque : la plupart de
  ses failles de 2026 venaient de là.

## Conséquences

- L'API accepte au plus 20 outils au schéma garanti (`strict`) par requête. Seuls les outils qui
  modifient quelque chose le gardent ; NEXUS valide lui-même l'entrée de tous.
- En mode Libre, les confirmations sont plus nombreuses après une lecture ; « Nouvelle conversation »
  rend au mode Libre ses effets. Un souvenir ou une note tirés d'un fichier piégé, une fois acceptés par
  l'utilisateur, passent dans les conversations suivantes sans la marque.
- Le texte lu est gardé dans la conversation, dans la base du profil, même si le fichier est supprimé.
- Le contenu d'un fichier lu est envoyé à Anthropic et compte dans le budget du profil.
- Le dossier personnel entier (`C:\Users\…`) ne s'ajoute pas : il faut choisir Documents, Images, etc.
- Un dossier autorisé sur une clé USB vaut aussi pour une autre clé montée sous la même lettre avec le
  même dossier : NEXUS ne reconnaît pas le disque.
- Un disque réseau ne s'ajoute pas, même monté sous une lettre.
- Un fichier caché, ou dans un dossier caché, n'est ni listé ni lu.
- Un fichier qui a plusieurs noms sur le disque (lien physique) n'est ni lu ni modifié, même quand
  l'utilisateur a créé ces liens lui-même. Il peut être déplacé ou jeté : seul ce nom-là change.
- Rien ne passe d'un disque à l'autre, et une clé USB sans corbeille refuse la mise à la corbeille.
- Un programme malveillant déjà présent sur le PC pourrait changer un dossier vide en jonction au
  moment exact d'une création ([ADR-0010](0010-modele-de-menace.md) exclut ce cas).
- En mode Libre, NEXUS peut déplacer jusqu'à 20 éléments par message sans demander ; rien n'est
  écrasé, mais il n'y a pas de bouton pour tout remettre en place.
- Une coupure de courant pendant la modification d'un fichier peut l'abîmer : il est réécrit sur
  place, pour garder ses droits et ses propriétés.
- Le nom des fichiers de secrets reste visible dans les listes et les recherches.
- Le filtre des secrets est une liste de noms connus : un secret dans un fichier ordinaire d'un
  dossier autorisé peut être lu.
- Le processus de lecture garde les droits de la session Windows : il est borné, pas enfermé. Une
  faille qui y ferait exécuter du code atteindrait les fichiers de l'utilisateur. Le risque est réduit
  par des bibliothèques en Rust, pas supprimé.
- `hayro` est jeune et dépend surtout d'une personne ; sa version est fixée et son extraction de texte
  est encore dite expérimentale. Un tableau ou des colonnes peuvent sortir dans le désordre.
- Un texte invisible d'un PDF est lu, car c'est ainsi qu'un scan reconnu porte le sien : un document
  peut donc dire à Claude ce que l'utilisateur ne voit pas. D6 en limite l'effet. Dans Word, le texte
  masqué directement est ignoré, pas celui qu'un style masque, un texte blanc ou une partie que Word
  n'affiche pas.
- Les `.doc`, `.docm`, `.odt`, `.xlsx` et `.pptx` ne sont pas lus, ni les commentaires et la numérotation
  des listes d'un document Word.
- Une base passée en v9 ne s'ouvre plus avec une version antérieure de NEXUS.
