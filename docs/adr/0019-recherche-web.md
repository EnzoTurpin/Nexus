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
  trouvée telle quelle. Claude ne peut donc pas fabriquer une adresse qui porterait un secret. Seules
  les adresses `http` et `https` sont gardées, sans adresse IP ni site du réseau local, sans nom d'utilisateur ni nom de site accentué, qui
  pourraient en imiter un autre.
- **D7. Capacité.** « Recherche sur le web » est décochée au départ, même pour un nouveau profil.
- **D8. Audit.** L'envoi est consigné avant de partir, puis son issue : une recherche approuvée et partie
  n'est jamais notée « non exécutée ». Ni mots ni adresses dans les journaux.
- **D9. Livraisons.** 9a : chercher. 9b : lire une page dont l'adresse est donnée par l'utilisateur ou
  vient d'une recherche.

## Conséquences

- Une page piégée peut encore fausser une réponse : D4 limite ce qu'elle fait faire, pas ce qu'elle fait
  dire. Les sources permettent de vérifier.
- D3 ne couvre que le contenu d'un fichier lu. Un souvenir, une note, un message ou un nom de fichier vu
  dans une liste peut se retrouver dans les mots
  d'une recherche sans que NEXUS demande, y compris sous l'influence d'une page piégée. Ces mots vont à
  Anthropic et à son moteur de recherche, pas au site piégé.
- Le résumé d'un petit modèle peut perdre un détail ou se tromper ; NEXUS n'a pas les pages entières.
- Un clic ouvre le vrai navigateur : la page y a les droits d'une page ordinaire, hors de NEXUS.
- Une recherche coupée par le réseau avant toute réponse n'est pas comptée.
- La recherche doit rester activée dans la console d'Anthropic ; sinon l'outil échoue et NEXUS le dit.
- Une base passée en v10 ne s'ouvre plus avec une version antérieure de NEXUS.
