# ADR-0017 : Ouverture d'applications

**Date** : 2026-12-22  
**Statut** : Proposé

## Contexte

L'étape 7 donne ses premiers outils à la capacité « Applications » : dire « ouvre Spotify » lance
Spotify. L'[ADR-0009](0009-politique-de-securite.md) demande déjà une liste blanche par profil et
interdit tout outil shell avant la phase 5. Une page ou un document piégé ne doit pas pouvoir
faire lancer un programme quelconque ([ADR-0010](0010-modele-de-menace.md)).

## Décision

- **D1. Tout, sauf ce qui est bloqué.** NEXUS peut ouvrir toutes les applications que le filtre (D3)
  propose, même installées plus tard. Chaque profil peut en bloquer dans ses réglages ; le PIN est
  redemandé à chaque changement. Choix de l'utilisateur du 2026-12-22, qui remplace la « liste
  blanche, par profil, des applications pilotables » de l'ADR-0009 pour l'ouverture seule ; la
  livraison 7a, avec une liste à cocher, n'a jamais servi à ouvrir. La base du profil (v7) garde
  l'identifiant bloqué et le nom que lui donnait Windows.
- **D2. Source.** La liste vient du dossier virtuel « Applications » de Windows (menu Démarrer),
  programmes classiques et applications du Store. L'interface n'envoie que des identifiants ; le
  cœur les compare à la liste relue et garde les noms donnés par Windows. Une application bloquée
  puis désinstallée reste bloquée, signalée introuvable, jusqu'à ce que le profil la décoche.
- **D3. Filtre.** Ne sont proposés que les programmes `.exe` et les applications empaquetées
  (Store), reconnues au nom de famille que Windows leur donne, les jeux lancés par un lien
  `steam://rungameid/…` ou Epic, et l'Explorateur de fichiers. Dans le dossier de Windows, seuls
  quelques accessoires (Bloc-notes, Paint, Table des caractères…) sont admis. Ailleurs, sont
  écartés les interpréteurs et terminaux connus, les installateurs, les désinstalleurs, les autres
  liens, et les noms qui cachent des caractères. Une entrée illisible, ou dont
  l'identifiant est partagé avec une entrée refusée, n'est pas proposée. L'écran montre le
  programme ouvert et signale les raccourcis qui lui passent des options.
- **D4. Ouverture seule.** L'application est lancée sans fichier, adresse ni argument choisis
  par le modèle. NEXUS ne la ferme pas et ne la pilote pas. Le risque est « réversible » : confirmé
  en mode Prudent, direct en mode Libre. Au moment d'ouvrir, la liste est relue et le filtre
  réappliqué ; c'est l'entrée relue qui est lancée, jamais une chaîne construite avec l'identifiant.
  Au plus 5 ouvertures par message. La capacité « Ouvrir des applications » est accordée d'office aux
  nouveaux profils ; un profil existant l'active dans ses réglages.
- **D5. Audit.** L'ouverture agit hors de la base : l'intention est consignée avant l'appel à
  Windows, puis l'issue (« started », puis « succeeded », « failed » ou « cancelled »), comme le demande l'amendement du 2026-12-18 de l'ADR-0009.
- **D6. Modèle.** Claude cherche une application par son nom et reçoit au plus 20 noms par recherche, 5
  recherches par message, dans un résultat d'outil et jamais dans le prompt système ; un nom ambigu est refusé. La
  liste complète du PC n'est jamais envoyée.
- **D7. Code.** Les appels Win32 vont dans une crate `nexus-windows`, seule autorisée à contenir du
  code `unsafe`, derrière une interface sûre. Aucune permission Tauri n'est ouverte à la fenêtre.
- **D8. Livraisons.** 7a : lecture de Windows, filtre et réglages ; 7b : outils, liste de blocage et
  activation de la capacité.

## Conséquences

- Hors du dossier de Windows, le filtre est une liste noire : un programme qui exécute des commandes sous un nom inconnu peut
  être proposé. Sans argument choisi par le modèle, l'ouvrir ne lance
  aucune commande ; en mode Prudent, l'utilisateur confirme encore chaque ouverture. En mode Libre, un
  texte piégé pourrait faire ouvrir une application non voulue, sans rien pouvoir y faire.
- Un raccourci garde ses propres arguments, fixés par son installateur : NEXUS ne les change pas.
- Un raccourci remplacé par un tiers garderait son identifiant ; il faut déjà
  pouvoir écrire dans la session Windows, hors du modèle de menace.
- Une application qui change d'identifiant, par exemple après une réinstallation, n'est plus bloquée.
- « cancelled » après « started » signifie une issue inconnue : l'arrêt est relu juste avant le
  lancement, mais Windows a pu être appelé au même instant.
- Les jeux ajoutés à la main dans Steam, les programmes d'un partage réseau et les raccourcis du
  Bureau à distance vers un serveur ne sont pas proposés.
- Windows peut demander une autorisation d'administrateur : NEXUS attend la réponse, et l'arrêt
  d'urgence cesse d'attendre sans pouvoir retirer la demande déjà affichée.
- Une base passée en v7 ne s'ouvre plus avec une version antérieure de NEXUS.
