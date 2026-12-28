# Journal des modifications

Format inspiré de « Keep a Changelog ». Versions selon SemVer.

## [Non publié]

### Ajouté — première couche lente (28/12/2026)

- Réglage « Première couche lente », activé par défaut : première couche à 30 mm/s (contours)
  et 40 mm/s (remplissage) au lieu de 50 et 80, puis retour progressif à la vitesse normale
  sur 3 couches (`slow_down_layers`) au lieu d'un passage direct à 200–300 mm/s. Aide
  « premiere_couche ».

### Ajouté — publication sur GitHub (28/12/2026)

- README anglais (`README.en.md`), captures d'écran (`docs/captures/`), installation depuis
  les Releases.
- `outils/paquet-rpm.sh` : paquets RPM de `takumi` et `takumi-orca` pour Fedora, construits
  dans un conteneur podman et vérifiés dans un second conteneur vierge (installation par dnf,
  bibliothèques, découpage réel, démarrage de l'interface sans écran).

### Ajouté — déplacement de la vue 3D (27/12/2026)

- « Préparer » et « Vue 3D » : glisser avec le clic droit déplace la vue (le modèle suit le
  pointeur), double clic droit pour revenir à la vue d'origine. Clic gauche inchangé.

### Corrigé — température du plateau (27/12/2026)

- Le moteur, sans type de plateau, découpait pour « Cool Plate » (ex. Generic PLA : 55 puis
  60 °C ; avec une bobine réglée à 60 °C : 65 puis 70 °C). Takumi impose désormais le plateau
  de l'Adventurer 5M (« Textured PEI Plate », comme le profil machine d'Orca).
- Bobine : la température de plateau de l'étiquette s'applique telle quelle, première couche
  comprise, quel que soit le type de plateau.
- Température de plateau affichée pour un profil : celle du plateau PEI texturé.

### Ajouté — validation de fin à distance (26/12/2026)

- Action `ValiderFin` (`/control` `stateCtrl_cmd {action: setClearPlatform}`, d'après
  ff-5mp-api-ts) : bouton « Valider la fin » (page Imprimante, après confirmation « objet
  retiré »), et validation automatique avant une impression confirmée (« plateau vide » coché)
  quand l'imprimante affiche encore la fin de la précédente. Simulateur et CLI
  (`valider-fin`) à jour. Pas encore essayé sur l'imprimante réelle.

### Ajouté — reprise après un échec (26/12/2026)

- Bouton « Effacer et réessayer » sous un envoi ou une commande en échec (« Préparer » et
  « Imprimante ») et « Actualiser l'imprimante » quand l'envoi est bloqué : efface le message,
  reconnecte l'imprimante et relit son état et ses fichiers, sans quitter Takumi ni perdre le
  plateau ou le découpage. « Préparer » indique le code quand l'imprimante signale une erreur.

### Ajouté — phase 4, onglet Filaments (26/12/2026)

- `takumi-core::filaments` : bobines enregistrées dans `filaments.json`, bobine en place,
  consommation notée à l'envoi d'un fichier découpé par Takumi et débitée à la fin de
  l'impression (part imprimée si annulée), journal des 100 dernières consommations.
- Onglet « Filaments » : fiches des bobines (couleur, profil, températures, restant), ajout et
  modification, mise en place, retrait confirmé, consommation récente ; aide « bobines » et
  « restant estimé ».
- « Préparer » : bobines proposées en tête des filaments, avec leurs températures (décalage des
  températures du profil de base, `SurchargeFilament`) ; alerte « filament insuffisant ».
- Accueil : « Nouvelle impression » ouvre « Préparer » (texte d'attente retiré).
- `outils/essai-interface.sh` : option `FILAMENTS`.

### Ajouté — phase 3, préparation des impressions (26/12/2026)

- `takumi-slicer` (nouveau) : lecture des modèles STL (binaire, texte), OBJ et 3MF (composants,
  transformations, unités, parties externes) ; plateau de l'Adventurer 5M (position, rotations,
  échelle, duplication, disposition automatique, vérification du volume et des
  chevauchements) ; profils Flashforge résolus et réglages du mode Simple ; découpage par le
  moteur OrcaSlicer en sous-processus, sans affichage, annulable, avec statistiques.
- `takumi-core::preparation` : état de la page « Préparer » (plateau, réglages enregistrés,
  découpage, aperçu des couches) ; aide : découpage, qualité, filament, remplissage, supports,
  bordure.
- Page « Préparer » : plateau 3D (sélection et déplacement à la souris), objets, réglages,
  découpage, aperçu des couches, envoi confirmé, enregistrement, ouverture d'un fichier découpé.
- Paquet `takumi-orca` (`outils/paquet-orca.sh`) : moteur OrcaSlicer 2.5.4 réduit à la ligne de
  commande (41 Mo au lieu de 191 Mo) et profils Adventurer 5M (`outils/orca-profils-ad5m.py`) ;
  dépendance du paquet `takumi`.
- `outils/essai-interface.sh` : options `MODELES` et `DECOUPER`.
- Avertissements du moteur traduits en français (objets flottants, porte-à-faux, surplombs,
  collisions), avec le nom de l'objet et un conseil.

### Ajouté — phase 2, première partie (25/12/2026)

- `takumi-printer` : `Action` (éclairage, pause, reprise, annulation, impression d'un fichier),
  `ClientHttp::executer`, `envoyer` (multipart, en-têtes d'OrcaSlicer 2.5.4), `fichiers`,
  `miniature`.
- `takumi-core::pilotage` : confirmation humaine obligatoire, conditions préalables, lecture
  fraîche avant décision, effet observé (« fait » ou « accepté mais non observé ») ;
  vérification des fichiers avant envoi ; `Moniteur::rafraichir`.
- `takumi-simulateur` : commandes de pilotage, envoi multipart, liste de fichiers, miniatures,
  pause / reprise / annulation, nivellement, journal des commandes reçues.
- `takumi-ui` : carte Commandes, fichiers de l'imprimante avec aperçus, envoi de fichier,
  fenêtre de confirmation avec liste de vérifications et option de nivellement.
- `takumi-cli` : `fichiers`, `eclairage`, `pause`, `reprise`, `annuler`, `imprimer`, `envoyer`
  (option `--confirme` obligatoire).

### Ajouté — notifications de bureau (25/12/2026)

- `takumi-core::notifications` : choix des notifications (première couche, fin avec durée et
  conseil, pause, annulation, erreur, connexion perdue pendant une impression, code refusé),
  sans répétition ni notification à la première connexion.
- Interface : envoi par le service de notifications du bureau (D-Bus, `notify-rust`) ;
  Paramètres → Notifications (activer, tester).

### Corrigé — assistant d'ajout (26/12/2026)

- Ligne de l'imprimante trouvée : hauteur d'après le contenu, bouton « Choisir » centré (il
  débordait sous la ligne).
- Fichiers de l'imprimante : noms coupés après « _ », « . » ou « - », zone du nom de deux
  lignes (boutons alignés), nom complet au survol ; cartes élargies pour occuper toute la
  largeur de la section.
- Page Imprimante : « Impression » et « Machine » de même hauteur, « Identité » (cinq valeurs
  en colonnes égales) et « Diagnostic avancé » en pleine largeur.

### Ajouté — paquet Debian (26/12/2026)

- `outils/paquet-deb.sh` : paquet `takumi` (amd64, Debian 13) avec `takumi`, `takumi-cli`,
  entrée de menu et icône ; version `0.1.0~alphaN+gitDATE.COMMIT`, vérifié par lintian.

### Ajouté — jumeau 3D (26/12/2026)

- `takumi-gcode` : lecture des `.gcode` et `.gcode.3mf`, trajets d'extrusion par couche (rôles
  `;TYPE:`, largeurs `;WIDTH:`, arcs G2/G3, extrusion absolue ou relative, ligne de purge
  rattachée à la première couche), maillage en rubans pour Qt Quick 3D.
- `takumi-core::jumeau` : couche affichée d'après l'état de l'imprimante (couche fantôme de
  reprise ignorée), copies locales des fichiers envoyés (20 dernières), chargement automatique
  quand le fichier en cours a une copie.
- Interface : page « Vue 3D » (plateau, imprimé, couche en cours, reste en transparence, buse,
  rotation et zoom à la souris), ouverture d'un fichier depuis l'ordinateur, aide « jumeau ».
- Simulateur : position de la buse (M114) qui suit la couche ; `outils/essai-interface.sh`
  accepte `JUMEAU=<fichier>`.

### Corrigé — cube d'usine (26/12/2026)

- Nombre total de couches masqué une fois l'impression terminée (annoncé faux par certains
  fichiers : 50 annoncées, fin à la couche 29).
- Temps restant absent (0) : estimation tirée de la progression, marquée « (estimé) » ; sinon
  « Indisponible » plutôt que « 0 s ».

### Validé sur l'imprimante réelle (25/12/2026)

- Éclairage (état seulement : aucune lampe montée), envoi sans impression, impression avec
  nivellement, pause et reprise. Annulation non encore essayée.

### Corrigé — d'après les essais réels

- Pause : la buse n'est pas maintenue chaude (texte de confirmation corrigé) ; reprise :
  vérification « aucun fil ne pend de la buse » (pas de nettoyage automatique).
- Reprise : état « heating » accepté comme effet ; couche fantôme (dernière couche annoncée
  pendant le réchauffage) ignorée par l'historique et l'affichage ; fin « terminée » déduite
  seulement si la progression dépasse aussi 90 %.
- Fin d'impression : l'état « terminée » dure jusqu'à la validation du message sur l'écran ;
  conseil affiché en conséquence. Simulateur aligné (pause, réchauffage de reprise).

### Ajouté — phase 1 (25/12/2026)

- `takumi-printer` : client HTTP 8898 (`/checkCode`, `/product`, `/detail`) tolérant aux champs
  absents ou mal typés ; état unifié HTTP + position TCP ; identité et capacités de l'Adventurer 5M.
- `takumi-core` : configuration XDG et codes d'accès (fichier 0600) ; surveillance adaptative
  avec reconnexion et ancienneté des données ; historique SQLite (début, fin, durée, fichier,
  résultat déclaré) ; contenus pédagogiques (`aide/fr.json`) ; modèle de présentation du tableau
  de bord ; service applicatif (assistant d'ajout, paramètres).
- `takumi-ui` : application Qt6/QML `takumi` — thèmes clair, sombre et système ; navigation
  (sections futures marquées « Bientôt ») ; assistant d'ajout (découverte, IP, code vérifié par
  `/checkCode`) ; Accueil ; Imprimante (températures et graphique, impression, machine,
  identité, diagnostic brut) ; Historique avec résultat déclaré ; Paramètres ; info-bulles.
- `outils/essai-interface.sh` : captures de l'interface sous Weston sans écran.

### Corrigé — après l'essai réel du 25/12/2026

- Historique : une impression dont l'état « terminée » n'a pas été vu (l'Adventurer 5M ne le
  garde qu'environ 5 s) est classée « terminée » si la dernière couche avait été observée
  (migration SQLite 2 : dernière progression et dernière couche).
- Tableau de bord : « Préparation (chauffe, nivellement) » au lieu de « Impression en cours »
  tant que rien n'est déposé (l'imprimante annonce « printing » dès la réception du fichier),
  avec explication pédagogique (`preparation`).
- `takumi-cli detail` : numéro de série pris dans `--sn` ou dans la configuration de Takumi,
  sans dépendre du port TCP (muet pendant le nivellement).
- Simulateur : scénario `impression` conforme à la machine réelle (« printing » dès la
  préparation, « completed » bref puis « ready »).

### Modifié

- L'outil de diagnostic s'appelle désormais `takumi-cli` ; `takumi` est l'application graphique.

### Ajouté — phase 0 (25/12/2026)

- Étude des protocoles Flashforge, des projets existants et de leurs licences (`docs/ETUDE.md`).
- Documentation du protocole de l'Adventurer 5M, statut de chaque fonction (`docs/PROTOCOLE-AD5M.md`).
- Architecture et décisions D1 à D10 (`docs/ARCHITECTURE.md`), feuille de route (`ROADMAP.md`).
- `takumi-printer` : découverte UDP, client TCP 8899 en lecture seule, analyse des réponses
  `M115`, `M105`, `M119`, `M114`, `M27`.
- `takumi-cli` : outil de diagnostic (découverte, lectures, surveillance).
- `takumi-simulateur` : Adventurer 5M simulée (TCP + HTTP), sept scénarios.
- Réponses réelles enregistrées comme données de test (TCP, découverte, HTTP `/detail`, `/product`).
- Essai reproductible de découpage sans interface avec OrcaSlicer (`outils/`).
- Licence AGPL-3.0-or-later, `AGENTS.md`, `SECURITY.md`, `docs/LICENCES.md`.
