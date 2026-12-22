# ADR-0017 : Ouverture d'applications

**Date** : 2026-12-22  
**Statut** : Proposé

## Contexte

L'étape 7 donne ses premiers outils à la capacité « Applications » : dire « ouvre Spotify » lance
Spotify. L'[ADR-0009](0009-politique-de-securite.md) demande déjà une liste blanche par profil et
interdit tout outil shell avant la phase 5. Une page ou un document piégé ne doit pas pouvoir
faire lancer un programme quelconque ([ADR-0010](0010-modele-de-menace.md)).

## Décision

- **D1. Liste par profil.** NEXUS n'ouvre que les applications cochées par le profil dans ses
  réglages ; aucune au départ, 100 au plus. Le PIN est redemandé à chaque changement. La liste vit
  dans la base du profil (v6) : l'identifiant de l'application et le nom que lui donnait Windows.
- **D2. Source.** La liste vient du dossier virtuel « Applications » de Windows (menu Démarrer),
  programmes classiques et applications du Store. L'interface n'envoie que des identifiants ; le
  cœur les compare à la liste relue et garde les noms donnés par Windows. Une application autorisée
  puis désinstallée reste dans la liste, signalée introuvable, jusqu'à ce que le profil la décoche.
- **D3. Filtre.** Ne sont proposés que les programmes `.exe` et les applications empaquetées
  (Store), reconnues au nom de famille que Windows leur donne. Dans le dossier de Windows, seuls
  quelques accessoires (Bloc-notes, Paint, Table des caractères…) sont admis. Ailleurs, sont
  écartés les interpréteurs et terminaux connus, les installateurs, les désinstalleurs, les liens
  web et `steam://`, et les noms qui cachent des caractères. Une entrée illisible, ou dont
  l'identifiant est partagé avec une entrée refusée, n'est pas proposée. L'écran montre le
  programme ouvert et signale les raccourcis qui lui passent des options.
- **D4. Ouverture seule (7b).** L'application est lancée sans fichier, adresse ni argument choisis
  par le modèle. NEXUS ne la ferme pas et ne la pilote pas. Le risque est « réversible » : confirmé
  en mode Prudent, direct en mode Libre. Au moment d'ouvrir, la liste est relue et le filtre
  réappliqué ; c'est l'entrée relue qui est lancée, jamais une chaîne construite avec l'identifiant.
- **D5. Audit (7b).** L'ouverture agit hors de la base : l'intention est consignée avant l'appel à
  Windows, puis l'issue, comme le demande l'amendement du 2026-12-18 de l'ADR-0009.
- **D6. Modèle (7b).** Seuls les noms des applications autorisées sont donnés à Claude, quand il en
  a besoin, dans un résultat d'outil et jamais dans le prompt système ; un nom ambigu est refusé. La
  liste complète du PC n'est jamais envoyée.
- **D7. Code.** Les appels Win32 vont dans une crate `nexus-windows`, seule autorisée à contenir du
  code `unsafe`, derrière une interface sûre. Aucune permission Tauri n'est ouverte à la fenêtre.
- **D8. Livraisons.** 7a : liste et réglages ; 7b : outils et activation de la capacité.

## Conséquences

- Hors du dossier de Windows, le filtre est une liste noire : un programme qui exécute des commandes sous un nom inconnu peut
  être proposé. L'accord explicite du profil, application par application, reste la vraie barrière.
- Un raccourci garde ses propres arguments, fixés par son installateur : NEXUS ne les change pas.
- Un raccourci remplacé par un tiers garderait son identifiant et son autorisation ; il faut déjà
  pouvoir écrire dans la session Windows, hors du modèle de menace.
- Les jeux Steam lancés par un lien ne sont pas proposés ; Steam lui-même l'est.
- Une base passée en v6 ne s'ouvre plus avec une version antérieure de NEXUS.
