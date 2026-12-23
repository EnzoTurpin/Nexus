# ADR-0021 : Refonte de l'interface autour d'un noyau

**Date** : 2026-12-23  
**Statut** : Proposé

## Contexte

L'interface de la phase 1 ([ADR-0015](0015-interface.md)) est lisible, mais neutre : des cartes centrées
sur fond bleu pétrole, avec un accent rose. NEXUS se veut dans l'esprit de JARVIS, et rien à l'écran ne
montre d'un coup d'œil ce qu'il est en train de faire. Des maquettes ont été présentées à l'utilisateur
le 2026-12-23, avec un plan en huit livraisons (L0 à L7).

## Décision

- **D1. Un noyau comme élément central.** Un dessin SVG à anneaux suit l'état de NEXUS : veille,
  écoute, réflexion, réponse, lecture à voix haute, accord demandé, arrêt. Il est décoratif pour les lecteurs d'écran
  (`aria-hidden`) : chaque état reste dit en toutes lettres ailleurs.
- **D2. Trois couleurs de lumière sur fond presque noir.** Cyan en temps normal, ambre quand NEXUS attend
  un accord ou signale un problème, rouge pour une action critique ou un arrêt d'urgence. La couleur
  ne porte jamais seule une information.
- **D3. Police.** Saira Semi Condensed (graisses 300, 400, 500 et 600, sous-ensemble latin, licence OFL)
  remplace Space Grotesk et Inter. Elle reste embarquée, sans appel réseau. Cette décision amende la D3 de
  l'ADR-0015.
- **D4. Mouvement.** Les anneaux tournent seulement pendant que NEXUS travaille ou parle, et l'onde bat quand il écoute ou
  parle. `prefers-reduced-motion`
  les fige, et le contraste élevé de Windows (`forced-colors`) garde des contours visibles.
- **D5. Arrêt d'urgence.** Il s'affiche dans une boîte modale à fermer, à la place du bandeau. Elle dit
  seulement ce que l'interface sait : l'arrêt a eu lieu.
- **D6. Demande d'accord.** Le délai restant se lit aussi sur un anneau du noyau. Le focus sur « Refuser »,
  Échap qui refuse et le délai avant « Autoriser » (ADR-0015, D10) ne changent pas.
- **D7. Code PIN.** Un anneau montre le nombre de chiffres saisis, jamais leur valeur.
- **D8. Repères du jour.** Autour du noyau : le prochain rappel, les tâches ouvertes et la dépense du mois.
  Une commande IPC `day_summary` lit les deux premiers pour le profil ouvert, et pour lui seul.
- **D9. Voix.** Le noyau montre « t'écoute » et « te parle » ([ADR-0020](0020-voix.md)). Le témoin écrit du micro
  reste sous la conversation : le noyau ne le remplace pas. Les boîtes modales, qui le cachent, le répètent.

## Conséquences

- L'état de NEXUS se lit de loin, et les moments qui demandent une décision se distinguent nettement.
- Le texte du prochain rappel est visible tant que le profil est ouvert, y compris par quelqu'un qui
  passe devant l'écran.
- La rotation des anneaux a un coût dans WebView2, à mesurer sur un vrai PC.
- La fenêtre s'ouvre en 1100 × 760, avec un minimum de 720 × 520 : sous 900 px de large, le noyau se
  réduit à un bandeau au-dessus de la conversation, où seul le prochain rappel reste affiché.
- L'arrêt d'urgence demande un geste de plus, pour fermer la boîte.
