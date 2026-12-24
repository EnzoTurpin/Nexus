# ADR-0023 : Clavier et souris

**Date** : 2026-12-24  
**Statut** : Accepté

## Contexte

L'utilisateur a essayé le regard sur l'écran ([ADR-0022](0022-regarder-l-ecran.md)) et accepté le plan de la
suite : NEXUS clique et écrit à sa place, dans une application ou dans le navigateur. C'est la capacité la
plus risquée. Un modèle peut se tromper de bouton, ou suivre un texte piégé affiché à l'écran, et un clic ne
dit pas d'avance ce qu'il déclenche.

## Décision

- **D1. Une tâche, un accord.** NEXUS propose une tâche. Une boîte à l'écran montre la tâche, l'application, le
  site si c'est un navigateur, et la limite de dépense. Un refus en cours de route termine la tâche. L'accord ne se donne jamais à la voix, et le mode Libre
  n'en dispense pas.
- **D2. Une seule fenêtre.** Avant chaque action, le code vérifie que la fenêtre de la tâche est au premier plan
  et que le point visé lui appartient. Sinon la tâche s'arrête sans agir. Une boîte de dialogue de la même
  application en fait partie.
- **D3. Applications choisies.** Chaque profil coche les applications où NEXUS peut agir ; la liste est vide au
  départ et le PIN est redemandé. Ne peuvent pas être cochés : terminaux et interpréteurs, gestionnaires de mots
  de passe connus, réglages et sécurité de Windows, jeux, NEXUS, et les raccourcis avec options, qui
  ouvriraient tout leur programme. Une application bloquée à l'ouverture l'est aussi ici. Une fenêtre lancée en administrateur est hors
  de portée : Windows le refuse.
- **D4. Arrêt.** Ctrl+Alt+Échap, le bouton « Arrêter » de la conversation, un geste de l'utilisateur à la souris ou au clavier, ou
  Windows verrouillé arrêtent la tâche avant l'action suivante. Pendant la tâche, NEXUS dit ce qu'il fait et où dans la
  conversation. Les touches et boutons enfoncés sont relâchés.
- **D5. Ce qui n'est jamais fait.** Écrire dans un champ signalé comme mot de passe ; la touche Windows, Alt+Tab
  et les raccourcis qui changent de fenêtre ; ouvrir un fichier téléchargé ; copier et coller, car le
  presse-papiers de l'utilisateur peut contenir un mot de passe, ni au clavier, ni par un bouton ou un menu ; écrire un nom de programme dans un champ d'une ligne, même dans une phrase (« Node.js ») : NEXUS ne sait pas reconnaître un champ de nom de fichier. Le contenu du champ est relu avant de le quitter. Un retour à la ligne ne s'écrit que dans une
  zone à plusieurs lignes : ailleurs, il peut mener à un champ de mot de passe.
- **D6. Second accord.** Avant un clic, le code lit le nom de l'élément visé. S'il évoque un envoi, une
  suppression, un achat ou une publication, s'il affiche un prix ou s'il est illisible, NEXUS redemande un
  accord. Un lien aussi, car il peut ouvrir le navigateur, sauf dans une page (D7) ; une molette ou une flèche qui change une valeur ; un
  chemin, une adresse ou une formule écrits dans un champ d'une ligne. La boîte montre le texte que NEXUS a écrit
  depuis l'accord précédent. Un double-clic hors d'un texte aussi, car il peut ouvrir un fichier. La touche Entrée aussi, sauf dans une zone de texte à plusieurs lignes d'une application autre qu'un navigateur.
- **D7. Navigateur.** Chrome et Edge seulement. L'adresse vient de la page elle-même, pas du texte de la barre
  d'adresse, qui se modifie. Elle est lue avant chaque image et chaque action, et relue après chaque image : un
  site que l'utilisateur n'a pas accepté n'est ni montré à Claude ni touché.
  - Un site est un nom complet : `mail.exemple.com` et `exemple.com` demandent chacun leur accord.
  - Une adresse illisible, un fichier, une page du navigateur ou du réseau local arrêtent la tâche.
  - Une liste de banques et de sites de paiement est toujours refusée, même dans un cadre posé sur un autre site.
    Le profil peut l'allonger, PIN redemandé, pas la raccourcir.
  - Hors de la page, NEXUS n'écrit que dans la barre d'adresse et ne clique que sur Précédent, Suivant et
    Recharger : ni onglet, ni menu, ni extension, ni fichier téléchargé. Une adresse `javascript:`, un fichier ou
    une autre application ne s'écrivent pas.
  - Un bouton qui paie ou commande est refusé, sans question.
  - Un lien vers une page d'un site déjà accepté se suit sans accord, si son nom est anodin et si son adresse ne
    porte pas de données (`?`). Sinon NEXUS demande, et la boîte montre où il mène.
  - L'accord vaut pour la page et ce qu'elle affiche, cadres d'autres sites compris. Agir dans un tel cadre
    demande un accord qui nomme son site. Dans le cadre d'un site refusé, tout geste est refusé, mais ce cadre
    reste visible dans l'image de la page.
  - La page défile à la molette. Hors d'une liste, les flèches haut et bas sont refusées : dans un champ, elles
    choisissent une suggestion du navigateur, qui remplirait le formulaire avec les données de l'utilisateur.
    Ctrl avec une touche de page change d'onglet, et est refusé. Tab, sur un élément qui se règle, demande un
    accord : une page peut y cacher un champ.
  - Une adresse déguisée par des lettres rares ou des signes invisibles, que le navigateur ramène à une adresse
    ordinaire, est refusée dans la barre d'adresse.
- **D8. Dépense.** Une tâche dispose de 0,50 $ et de 30 actions. Arrivée à l'une des deux limites, elle se met en
  pause : une notification Windows et une boîte proposent une nouvelle tranche. Sans réponse en 2 minutes, elle
  s'arrête. Le budget du mois ([ADR-0012](0012-budget-par-profil.md)) reste infranchissable.
- **D9. Requêtes à part.** La tâche se déroule hors de la conversation, avec l'outil `computer_toolset_20260801`
  d'Anthropic. Les images ne montrent que la fenêtre de la tâche, ne sont gardées nulle part, et la
  conversation ne reçoit que le résultat écrit. C'est un contenu extérieur
  ([ADR-0018](0018-fichiers.md), D6).
- **D10. Journal.** Chaque action est consignée avant d'être faite, puis son issue : son type, jamais l'application, le
  texte écrit, le nom de l'élément ni l'adresse. Le journal ne nomme pas non plus les applications ouvertes.
- **D11. Capacité.** « Clavier et souris » est décochée au départ, et demande aussi « Regarder l'écran ».
- **D12. Livraisons.** 11a : gardes, essayées sur une fenêtre de test, sans modèle. 11b : réglages. 11c : tâche
  dans une application. 11d : navigateur. Audit de sécurité avant 11c et 11d.

## Conséquences

- D6 n'est pas une garantie : une application peut mal nommer ses boutons, ou mentir. D1, D2, D3 et D7 limitent
  ce qu'une erreur peut toucher.
- La liste des terminaux, jeux et gestionnaires de mots de passe écartés n'est pas complète : la vraie limite est
  ce que le profil coche. Une application qui n'est plus proposée perd son autorisation.
- Un voile transparent posé sur tout l'écran par un autre programme (pilote graphique, messagerie de jeu) n'est pas
  noirci dans l'image, sinon la tâche ne verrait plus rien : ce qu'il affiche au-dessus de la fenêtre part avec elle.
  Une notification de Windows, que l'énumération des fenêtres peut ignorer, aussi.
- Une banque absente de la liste n'est arrêtée que par l'accord sur le site.
- Dans le navigateur, NEXUS agit avec les comptes où l'utilisateur est connecté. Une page piégée peut tenter de
  le détourner : les accords par site et par geste sensible limitent les dégâts, sans les exclure.
- Un site accepté peut en envoyer les données ailleurs sans changer d'adresse : NEXUS ne le voit pas.
- Un lien suivi sans accord peut quand même agir, si le site le permet par une simple adresse, ou renvoyer vers un
  autre site : l'adresse est relue après, une fois la page demandée.
- Une page peut passer un instant à un autre site puis revenir entre deux lectures de l'adresse. La fenêtre est
  étroite, mais une image de cet autre site pourrait partir.
- L'image montre toute la fenêtre : titres des autres onglets, favoris, et noms de fichiers d'une boîte
  « Ouvrir ».
- Le navigateur envoie ce qui s'écrit dans la barre d'adresse à son moteur de recherche, avant Entrée.
- Aller sur un site demande souvent deux accords : la touche Entrée, puis le site.
- Les applications qui n'exposent pas leurs boutons à Windows demanderont un accord à presque chaque clic.
- L'utilisateur ne peut pas se servir de son PC pendant une tâche : y toucher l'arrête.
- Une tâche de 10 étapes coûterait environ 25 centimes, d'après le prix mesuré d'un regard. À mesurer en 11c.
