# ADR-0019 : Recherche sur le web

**Date** : 2026-12-23  
**Statut** : Proposé

## Contexte

L'étape 9 permet à NEXUS de chercher une information sur le web. Deux risques en découlent : une page
piégée peut tenter de diriger Claude ([ADR-0010](0010-modele-de-menace.md)), et les mots cherchés
partent vers l'extérieur, donc une recherche peut faire sortir le contenu d'un fichier lu avant.
Chaque recherche se paie.

## Décision

- **D1. Une requête à part.** NEXUS ne donne pas l'outil web d'Anthropic à la conversation. Son propre
  outil `search_web` envoie une requête séparée qui contient seulement les mots cherchés : ni la
  conversation, ni les souvenirs, ni le nom du profil. Le pays (France) et le fuseau de Paris y sont joints
  pour situer les résultats.
- **D2. Un petit modèle.** Claude Haiku 5.5 fait la recherche avec l'outil `web_search_20250305` et rend
  un résumé de 300 mots avec ses sources. Le modèle principal reçoit ce résumé comme une donnée, jamais
  comme une consigne, et non les pages entières.
- **D3. Quand NEXUS demande.** Chercher ne demande rien dans une conversation ordinaire. Dans une
  conversation qui a lu un fichier, chaque recherche demande un accord, en mode Prudent comme en mode
  Libre, et montre les mots exacts.
- **D4. Après un résultat web.** La prudence de l'[ADR-0018](0018-fichiers.md) (D6) s'applique : toute
  action qui change quelque chose demande un accord jusqu'à une nouvelle conversation. Les recherches
  suivantes restent libres. La base du profil (v10) garde une marque par origine, fichier ou web.
- **D5. Coût.** Une recherche coûte 0,01 $, plus la lecture par Haiku 5.5, en général moins d'un centime. Les
  deux comptent dans le budget du profil, vérifié avant chaque recherche. Un message en permet 5, échecs
  compris, et chacune s'arrête au bout de 60 secondes. L'arrêt d'urgence l'interrompt ; son coût est alors estimé, et compté si la
  recherche avait commencé.
- **D6. Sources.** La réponse finit par ses sources, avec leur adresse entière. Une adresse se clique
  dans la réponse ; le cœur ne l'ouvre, dans le navigateur, que si une recherche de la conversation l'a
  trouvée telle quelle, ou si NEXUS vient d'en lire la page (D10). Claude ne peut donc pas fabriquer une
  adresse qui porterait un secret. Seules
  les adresses `http` et `https` sont gardées, sans adresse IP ni site du réseau local, sans nom d'utilisateur ni nom de site accentué, qui
  pourraient en imiter un autre.
- **D7. Capacité.** « Recherche sur le web » est décochée au départ, même pour un nouveau profil.
- **D8. Audit.** L'envoi est consigné avant de partir, puis son issue : une recherche approuvée et partie
  n'est jamais notée « non exécutée ». Ni mots ni adresses dans les journaux.
- **D9. Lire une page.** L'outil `read_web_page` envoie lui aussi une requête à part, avec
  `web_fetch_20250910` et Haiku 5.5, qui rend un résumé de 400 mots. D3, D4, D7 et D8 s'y appliquent :
  après la lecture d'un fichier, l'utilisateur voit l'adresse et donne son accord à chaque page.
- **D10. Quelles adresses.** NEXUS ne lit qu'une adresse que l'utilisateur a écrite dans la
  conversation, ou qu'une recherche de la conversation a trouvée, telle quelle : un paramètre ajouté
  suffit à la faire refuser, avant toute question. Les adresses IP et les sites du réseau local sont
  refusés. L'adresse est le seul message de la requête. La question de Claude va dans les consignes,
  d'où l'outil d'Anthropic n'ouvre aucune adresse : elle ne peut pas désigner une autre page. NEXUS
  refuse aussi une question qui contient une adresse, et une réponse où une autre page a été ouverte.
  « Écrite par l'utilisateur » comprend un texte collé et un nom de site seul (`lemonde.fr`), sauf un nom
  de fichier comme `rapport.zip`.
- **D11. Coût d'une page.** Pas de prix fixe, seulement les jetons lus : au plus 40 000 pour une page, soit
  moins d'un centime. Un message permet 5 lectures, échecs compris.
- **D12. Livraisons.** 9a : chercher. 9b : lire une page.

## Conséquences

- Une page piégée peut encore fausser une réponse : D4 limite ce qu'elle fait faire, pas ce qu'elle fait
  dire. Les sources permettent de vérifier.
- D3 ne couvre que le contenu d'un fichier lu. Un souvenir, une note, un message ou un nom de fichier vu
  dans une liste peut se retrouver dans les mots
  d'une recherche sans que NEXUS demande, y compris sous l'influence d'une page piégée. Ces mots vont à
  Anthropic et à son moteur de recherche, pas au site piégé ; la lecture d'une page est traitée plus bas.
- Le résumé d'un petit modèle peut perdre un détail ou se tromper ; NEXUS n'a pas les pages entières.
- La limite de 40 000 jetons ne vaut pas pour un PDF : un très long document peut coûter plusieurs dizaines
  de centimes. Le budget est vérifié avant la lecture, pas pendant.
- C'est Anthropic qui ouvre la page, sans les comptes de l'utilisateur : une page qui demande de se
  connecter, ou qui s'affiche avec du JavaScript, peut ne pas se lire. Le contenu peut venir de son cache.
- Le site voit passer l'adresse entière. Un lien qui agit quand on l'ouvre (désinscription, validation) agirait
  aussi ; Claude a pour consigne de ne pas en ouvrir, mais rien ne l'en empêche techniquement.
- Claude choisit encore quelle adresse connue lire, sans accord tant qu'aucun fichier n'a été lu. Une page
  piégée qui aurait fait indexer d'avance une adresse par secret possible (`…/0000` à `…/9999`) pourrait
  apprendre un code court tiré d'une note ou d'un souvenir, en faisant chercher puis lire la bonne. C'est
  lent et demande que la recherche cite cette adresse : le risque est accepté, faute de quoi chaque page
  trouvée demanderait un accord.
- Une adresse peut rediriger vers une autre page, sans que NEXUS le montre. Le contrôle du réseau local
  porte sur le nom du site, pas sur l'adresse IP où il mène.
- La question posée sur une page n'est pas montrée avec l'adresse. Elle va à Anthropic, jamais au site.
- Un clic ouvre le vrai navigateur : la page y a les droits d'une page ordinaire, hors de NEXUS.
- Une recherche coupée par le réseau avant toute réponse n'est pas comptée.
- La recherche doit rester activée dans la console d'Anthropic ; sinon l'outil échoue et NEXUS le dit.
- Une base passée en v10 ne s'ouvre plus avec une version antérieure de NEXUS.
