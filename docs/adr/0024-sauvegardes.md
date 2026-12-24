# ADR-0024 : Sauvegardes

**Date** : 2026-12-24  
**Statut** : Proposé

## Contexte

Les bases de NEXUS n'existaient qu'en un exemplaire : une panne du disque, un fichier abîmé ou une erreur
de manipulation faisait tout perdre. Le principe est accepté depuis le 2026-12-24 : une copie par jour sur le
PC, et une seconde dans un dossier choisi. Cet ADR en fixe les détails.

## Décision

- **D1. Contenu.** Le registre et la base de chaque profil. La clé d'API n'y est pas : elle reste dans le
  Gestionnaire d'identifiants Windows. Les modèles de voix se retéléchargent.
- **D2. Rythme.** Au lancement puis toutes les heures, NEXUS sauvegarde le jour (heure de Paris) s'il ne l'est
  pas encore. Aucun PIN n'est demandé : rien n'est montré.
- **D3. Copie sûre.** SQLite écrit la copie (`VACUUM INTO`), même quand le profil est ouvert. Elle est relue
  (`quick_check`), puis le dossier prend sa date : un dossier daté est toujours complet.
- **D4. Durée.** Les 7 derniers jours sauvegardés sont gardés dans chaque emplacement.
- **D5. Second emplacement.** Choisi dans les paramètres généraux par la fenêtre de Windows, quand aucun profil
  n'est ouvert ; l'interface n'envoie jamais de chemin. Un disque entier convient ; un partage réseau et les
  dossiers de Windows, des programmes et de NEXUS sont refusés. NEXUS y crée « Sauvegardes NEXUS » et n'écrit
  que si ce dossier existe : un autre disque branché sous la même lettre ne reçoit rien.
- **D6. Hors de portée de l'agent.** « Sauvegardes NEXUS » ne s'autorise pas comme dossier d'un profil et ses
  fichiers sont refusés à l'agent : ils contiennent les conversations de tous.

- **D7. Restaurer.** À l'écran des profils, dans les paramètres : un profil, une copie du PC ou du dossier
  choisi, et le PIN du profil. La copie est relue avant l'échange, et une copie abîmée ou écrite par une
  version plus récente est refusée sans rien changer. Seule la base du profil revient en arrière : son PIN et
  ses réglages, tenus par le registre, restent ceux d'aujourd'hui.
- **D8. État remplacé.** Il est gardé 7 jours à côté de la base (`….avant-restauration`), un fichier par
  restauration. Pour y revenir : quitter NEXUS, puis le renommer en `<profil>.sqlite`.

## Conséquences

- Une panne du disque ne fait plus tout perdre, si un second emplacement est choisi.
- Un souvenir oublié survit dans les copies jusqu'à ce que 7 autres jours soient sauvegardés, et sur un disque
  débranché tant qu'il n'est pas rebranché. L'écran le dit.
- Les copies ne sont pas chiffrées, comme les bases ([ADR-0007](0007-profils.md)). Qui trouve la clé USB lit
  les conversations, et peut essayer tous les codes PIN sur leurs empreintes. L'écran le dit aussi.
- Une copie abîmée ou un disque plein est journalisé ; l'écran montre alors une date ancienne.
- Restaurer fait aussi reculer le journal d'audit et la dépense du mois du profil : le budget mensuel peut alors
  être dépassé du montant oublié. Un rappel passé depuis la copie est signalé comme manqué.
- Sur un nouveau PC, il faut d'abord recréer le profil sous le même nom, puis choisir le dossier des copies.
