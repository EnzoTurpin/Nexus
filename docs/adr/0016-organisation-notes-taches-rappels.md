# ADR-0016 : Organisation : notes, tâches et rappels

**Date** : 2026-12-21  
**Statut** : Proposé

## Contexte

La phase 2 donne ses premiers outils à la capacité « Organisation » (notes, tâches et rappels),
prévue depuis l'[ADR-0009](0009-politique-de-securite.md) et grisée dans l'interface jusqu'ici
([ADR-0015](0015-interface.md), D2). Les choix suivants ont été faits le 2026-12-21 :

- l'organisation est la première livraison de la phase 2, avant les applications, les fichiers et
  la recherche web ;
- un rappel prévient par une notification Windows, et NEXUS démarre avec Windows, masqué dans la
  zone de notification ; un interrupteur des paramètres généraux le désactive ;
- un rappel manqué, PC éteint, est signalé au lancement suivant ;
- pas de rappel récurrent dans cette version ;
- un nouveau profil reçoit l'organisation avec la mémoire ; un profil existant la coche lui-même.

Un rappel appartient à un profil, mais il doit sonner même quand ce profil n'est pas ouvert, alors
que sa base ne s'ouvre qu'avec la preuve de son déverrouillage ([ADR-0013](0013-registre-des-profils.md)).

## Décision

- **D1. Données.** Notes, tâches et rappels vivent dans la base du profil
  ([ADR-0006](0006-stockage-sqlite-par-profil.md)), migration v2 et suivantes :
  - une note est un texte de 2 000 caractères au plus, cherchable sans accents (FTS5) ;
  - une tâche a un titre de 200 caractères au plus, une date d'échéance civile facultative, sans
    notification, au format `AAAA-MM-JJ` seul (une heure est refusée) ; la boîte de confirmation écrit
    l'échéance avant le titre, « aucune » s'il n'y en a pas, et une date de fin
    quand elle est faite ;
  - un rappel a un texte de 200 caractères au plus, un instant d'échéance et un état (en attente,
    notifié, manqué, annulé).
  Les textes suivent les règles des souvenirs : une seule ligne, sans caractère invisible ni
  contrôle de direction, car ils sont montrés dans la boîte de confirmation.
- **D2. Outils et risques**, comme ceux de la mémoire :

  | Outil | Risque | Plafond par message |
  |---|---|---|
  | `create_note`, `add_task` | réversible | 3 notes, 5 tâches |
  | `set_reminder` (toujours confirmé : il produit une notification Windows hors de NEXUS) | sensible | 3 rappels |
  | `search_notes`, `list_tasks`, `list_reminders` | lecture | — |
  | `set_task_done` (faite ou de nouveau à faire ; la première date de fin est gardée) | réversible | — |
  | `update_note`, `update_task`, `cancel_reminder` | sensible | — |
  | `delete_note`, `delete_task` | critique | — |

  Modifier, annuler ou supprimer relit l'élément pour le montrer, et n'agit que s'il n'a pas
  changé depuis ; sans élément montré, l'action est refusée, plus strictement que pour la
  mémoire, qui modifie alors sans comparer. Une lecture rend au plus 10 éléments (20 tâches ou rappels, et la liste dit si elle est
  coupée) ; une recherche
  de notes vide rend les plus récentes ; les identifiants de tâches ne sont jamais réutilisés,
  car `set_task_done` agit sur l'identifiant seul ; une recherche suit les mêmes règles de texte. Une note tenant sur une ligne, une liste s'y écrit avec
  des virgules ou des points-virgules.
- **D3. Dates.** Le modèle donne l'heure locale de Paris (`AAAA-MM-JJTHH:MM`), comme le message de
  date qu'il reçoit. Une heure qui n'existe pas (passage à l'heure d'été) est refusée ; une heure
  ambiguë (passage à l'heure d'hiver) prend sa première occurrence. Un rappel dans le passé ou à
  plus de deux ans est refusé.
- **D4. Index des échéances.** Le registre commun garde, pour chaque rappel en attente, le profil,
  l'identifiant du rappel et l'instant ; jamais son texte. La base du profil fait foi : la
  session, et non l'agent, recopie l'index à l'ouverture du profil, après chaque échange et à sa
  fermeture. Un profil garde au plus 100 rappels en attente. Dans le doute, un rappel sonne une fois de trop plutôt
  que pas du tout.
- **D5. Notification.** Si le rappel appartient au profil ouvert, la notification montre son
  texte ; sinon « Rappel pour <nom> ». Le texte apparaît quand le profil est ouvert : chaque
  notification porte son profil, et NEXUS efface celles du profil quand il se verrouille ou
  change de profil, et toutes au lancement (après un arrêt brutal), pour qu'un texte ne reste
  pas lisible dans le centre de notifications de Windows ; à la sortie aussi, et au redémarrage
  de Windows. Limites : une application tuée laisse ses notifications jusqu'au lancement
  suivant ; un effacement refusé par Windows est seulement journalisé ; la base de
  notifications de Windows peut garder des traces des lignes effacées ; en développement,
  l'effacement vise l'identifiant de PowerShell et touche aussi ses autres notifications. La notification rappelle l'heure
  prévue (« Programmé pour le … »). Un ordonnanceur
  du cœur Rust se réveille à la prochaine échéance, et au moins chaque minute pour suivre un saut
  d'horloge ou une sortie de veille. Une échéance dépassée de plus de cinq minutes est manquée :
  elle n'a pas sa propre notification, mais une annonce groupée par profil (« 3 rappels manqués
  pour <nom> »), sans aucun texte même si le profil est ouvert. Le nombre
  couvre tous les rappels non vus du profil ouvert ; pour un profil verrouillé, ceux manqués
  depuis sa dernière ouverture. Une annonce remplace la précédente ; elle n'est pas refaite au lancement suivant, la bannière (D7) prend le relais.
- **D6. Audit des notifications**, qui précise l'amendement du 2026-12-18 de l'ADR-0009 : l'index
  note l'intention avant d'appeler Windows, puis l'issue ; l'entrée d'audit du profil est écrite
  tout de suite s'il est ouvert, sinon à son ouverture, avant de recopier l'index : un rappel
  ne sonne jamais deux fois. Pour le profil ouvert, le rappel est marqué sonné avant d'appeler
  Windows : une annulation simultanée apprend qu'il a déjà sonné. Une sonnerie restée « en
  cours » (application arrêtée pendant l'appel) compte comme manquée, et est annoncée au lancement suivant. L'entrée d'audit porte
  l'identifiant du rappel. L'index commun reste modifiable par quiconque ouvre le fichier : ce
  qu'il rapporte d'un profil verrouillé n'est pas une preuve.
- **D7. Interface.** Aucun nouvel événement global ([ADR-0014](0014-session-et-contrat-ipc.md)) :
  l'interface demande les rappels manqués par une commande, à l'ouverture du profil et quand la
  fenêtre reprend le focus. Une bannière montre le texte et l'heure des 20 plus récents, avec le
  total, y compris ceux dont Windows a refusé la notification. « J'ai vu » est noté dans la base
  du profil (v5) pour les seuls rappels montrés : les suivants apparaissent ensuite. Limite : un
  rappel manqué pendant que la fenêtre garde le focus n'apparaît qu'au prochain retour sur elle ;
  l'annonce de Windows le signale entre-temps.
- **D8. Dépendances.** La crate `windows` (notifications WinRT, que le plugin de Tauri ne sait
  pas effacer par groupe) et la crate `auto-launch` (démarrage avec Windows), appelées seulement
  depuis Rust : aucune permission n'est ouverte à la fenêtre. `tauri-plugin-autostart` est
  écarté : il inscrit NEXUS pour tous les comptes du PC quand l'application tourne en
  administrateur, sans réglage pour l'éviter.
- **D9. Livraisons.** 6a notes ; 6b tâches ; 6c rappels et notifications ; 6d démarrage avec
  Windows et rappels manqués.
- **D10. Démarrage avec Windows.** NEXUS installé s'inscrit pour l'utilisateur courant avec
  `--hidden` : il démarre sans fenêtre, dans la zone de notification. L'inscription est faite
  d'office une seule fois, notée dans le registre (v4) avant d'agir ; ensuite Windows fait foi, et
  une désactivation dans le Gestionnaire des tâches est respectée. Le réglage est commun aux
  profils et sans PIN, comme la clé d'API. Le désinstalleur retire l'inscription ; après une
  réinstallation qui garde les données, elle n'est pas refaite d'office. En développement, rien
  n'est inscrit. Limites acceptées : une fenêtre compromise pourrait changer ce
  réglage, mais ni le programme lancé ni ses arguments ; une entrée « NEXUS » posée par un tiers
  pour tous les comptes est lue comme la nôtre, et retirée si NEXUS tourne en administrateur.

## Conséquences

- Les notes et les tâches restent dans la base du profil, séparées de l'autre profil comme la
  mémoire. Supprimer une note l'efface de sa table et de l'index de recherche, mais pas des
  conversations qui l'ont citée, en ajout seul ([ADR-0004](0004-historique-append-only.md)).
- Une base passée en v2 ou au-delà ne s'ouvre plus avec NEXUS 0.1.0 (`DATA_TOO_NEW`).
- Le registre commun apprend qu'un profil a un rappel et quand, mais rien de son contenu.
- En développement, la notification Windows est attribuée à PowerShell ; elle ne porte le nom de
  NEXUS qu'une fois l'application installée.
- Les définitions des nouveaux outils s'ajoutent au début de chaque requête : leur coût est couvert
  par le cache de l'API. Elles changent la configuration figée : une conversation existante est
  résumée à sa reprise, puis passe à la nouvelle configuration
  ([ADR-0011](0011-conversation-continue-et-compaction.md)), ce qui coûte une requête.
- Un rappel ne sonne que si NEXUS tourne ; le démarrage avec Windows et le rattrapage en limitent
  les manques.
