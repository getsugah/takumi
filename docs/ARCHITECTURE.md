# Architecture de Takumi

État : phase 0 validée techniquement le 25/12/2026 sur Kaji (Debian 13, Qt 6.8.2, Rust 1.100).
Les décisions sont numérotées (D1…) ; toute remise en cause doit être documentée ici.

## Vue d'ensemble

```
            ┌──────────────── takumi (application Qt6/QML) ────────────────┐
            │  QML : pages, composants, illustrations, info-bulles         │
            │  ── pont cxx-qt (objets QML écrits en Rust) ──               │
            │  takumi-core : état, surveillance, historique, configuration │
            │    ├─ takumi-printer   (adaptateurs imprimantes)             │
            │    ├─ takumi-slicer    (modèles, plateau, profils, Orca)     │
            │    ├─ takumi-gcode     (trajets, maillage, jumeau 3D)          │
            │    ├─ takumi-advisor   (règles déterministes)     [phase 4]  │
            │    └─ takumi-camera    (sources vidéo)            [phase 5]  │
            └──────────────────────────────────────────────────────────────┘
                     │ TCP 8899 / HTTP 8898 / UDP 48899      │ sous-processus
                     ▼                                       ▼
             Adventurer 5M (firmware d'origine)      orca-slicer --slice … (takumi-orca)

  takumi-cli        : diagnostic en ligne de commande (même cœur)
  takumi-simulateur : imprimante simulée pour les tests
  takumi-service    : même cœur sans interface + API locale     [phase 6]
```

Règle structurante : **aucune logique métier dans QML ni dans le pont**. `takumi-core` et les
crates en dessous ne dépendent pas de Qt et fonctionnent sans interface (tests, CLI, futur
service).

## Décisions

### D1 — Rust + Qt6/QML, pont cxx-qt — validé

- cxx-qt 0.10 compile avec le Qt 6.8.2 de Debian 13 sans configuration particulière ; un objet
  QML écrit en Rust (propriétés, méthode invocable) a été lu par QML.
- Alternatives écartées : interface en Rust pur (Slint, egui : pas de 3D intégrée équivalente
  ni l'écosystème QML) ; C++ pour le cœur (moins sûr, moins adapté aux protocoles réseau).
- Fedora : paquets `qt6-qtdeclarative-devel`, `qt6-qtquick3d-devel` ; construction à valider.

### D2 — Visualisation 3D : Qt Quick 3D — validé

- Rendu matériel vérifié sous Wayland (Weston sans écran, Radeon RX 6700 XT, OpenGL 4.6),
  capture d'image à l'appui. En mode `offscreen` (rendu logiciel), Qt Quick 3D ne dessine rien :
  les tests d'interface utilisent donc un Weston sans écran.
- Modèles et trajectoires : géométries construites en Rust et transmises par
  `QQuick3DGeometry` (maillages, rubans par couche, instanciation pour les grands volumes).
  Mis en œuvre pour le jumeau 3D (phase 2) : `takumi-gcode` produit un tampon de sommets
  (position + normale) trié par couche ; la classe C++ `GeometrieTrajets` (seul code C++ de
  Takumi, compilé par cxx-qt-build) n'en dessine qu'une plage, ce qui sépare couches imprimées,
  couche en cours et reste à imprimer sans recalcul. La buse est dessinée dans une vue 3D
  superposée (même caméra) : les couches transparentes empilées la masqueraient.
- Licence : Qt Quick 3D est sous GPL-3, compatible avec l'AGPL-3.0 de Takumi.
- Écartés : moteur 3D maison ; Qt 3D (abandonné par Qt) ; intégration d'un moteur externe
  dans QML (complexité sans bénéfice ici).

### D3 — Découpage : OrcaSlicer en sous-processus — validé

Voir [ETUDE.md §2](ETUDE.md). Version épinglée, profils JSON du dépôt Orca résolus par
Takumi, progression par `--pipe`, résultats par `result.json` et `--export-statistics`.
Le découpage tourne hors du fil de l'interface et peut être annulé (arrêt du processus).

### D4 — Communication avec l'Adventurer 5M

- **HTTP 8898 pour l'état** (`/detail` : statut, températures, progression 0–1, couches,
  durée, temps restant, erreur, buse, espace disque, éclairage) — validé avec le code d'accès.
- **TCP 8899 en complément** : position des axes (`M114`), et commandes absentes de l'API HTTP.
- **Une file de commandes par imprimante** : jamais deux requêtes simultanées vers le même
  contrôleur. Connexion TCP persistante (validée), requêtes HTTP successives.
- **Interrogation adaptative et configurable** : 2 s pendant une impression, 10 s au repos,
  30 s sans interface ouverte (phase 6) ; espacement croissant après des erreurs ; retour à la
  normale à la première réponse valide.
- **Reconnexion automatique** avec délai croissant ; les dernières valeurs restent affichées avec
  leur ancienneté, jamais présentées comme actuelles.
- **Aucune commande physique** sans action explicite ; aucune répétition automatique d'une
  commande non idempotente après une erreur réseau (on relit l'état à la place).
- Découverte UDP au démarrage et sur demande ; l'imprimante est identifiée par son numéro de
  série, ce qui permet de la retrouver si son adresse IP change.

### D5 — Abstraction par capacités

`takumi-printer` expose un trait d'adaptateur et un ensemble de **capacités** déclarées par
l'adaptateur selon le modèle et le firmware (lecture des températures, éclairage, envoi de
fichier, pause, caméra…). L'interface n'affiche une fonction que si la capacité est présente et
validée. Adaptateurs prévus : Flashforge (phase 1–2), puis Moonraker/Klipper et Marlin (phase 7).

### D6 — Données locales

| Donnée | Emplacement | Format |
|--------|-------------|--------|
| Configuration, imprimantes | `~/.config/takumi/` (`$XDG_CONFIG_HOME`) | TOML, versionné pour les migrations |
| Codes d'accès des imprimantes | `~/.config/takumi/secrets.toml`, droits 0600 | jamais journalisés ni affichés en clair |
| Historique, bobines, statistiques | `~/.local/share/takumi/takumi.sqlite` | SQLite, migrations numérotées |
| Profils personnalisés | `~/.local/share/takumi/profils/` | JSON compatible Orca |
| Caches (découpage, vignettes) | `~/.cache/takumi/` | effaçable |

Aucune télémétrie. Aucune donnée ne quitte la machine sans action explicite.

### D7 — Processus

Phase 1 à 5 : un seul processus (`takumi`) qui contient le cœur. Phase 6 : `takumi-service`
(service utilisateur systemd) porte la surveillance et l'API locale ; l'interface devient alors
cliente du service. Le cœur est conçu dès maintenant pour tourner sans interface.

### D8 — API locale (phase 6)

Socket Unix dans `$XDG_RUNTIME_DIR/takumi/`, droits de l'utilisateur seul, protocole JSON-RPC
versionné, événements poussés. Quatre niveaux d'autorisation : consultation, préparation,
modification, opérations physiques (confirmation humaine obligatoire). Aucun G-code libre.
HTTP local optionnel, désactivé par défaut, jamais exposé sur le réseau sans configuration.

### D9 — Langue et pédagogie

Textes d'interface en français, via `qsTr()` (prêts pour la traduction). Les contenus
pédagogiques (info-bulles, glossaire, diagnostics) sont des **données** versionnées
(fichiers structurés), pas du texte dispersé dans le code : relecture, tests de complétude
(chaque paramètre exposé a son aide) et traduction en sont facilités. Le terme technique
standard (souvent anglais) accompagne toujours le libellé français.

### D10 — Qualité

- Tests unitaires et d'intégration Rust ; réponses réelles enregistrées comme données de test.
- `takumi-simulateur` : scénarios repos (réel), impression, terminée, erreur, coupure, réponse
  incomplète, imprimante muette.
- Tests d'interface : application lancée sous Weston sans écran, captures comparées.
- Les tests automatisés ne contactent jamais l'imprimante réelle. Les essais physiques sont
  séparés, autorisés explicitement et supervisés.
- Journalisation avec `tracing` (niveaux, fichiers tournants dans `~/.local/state/takumi/`).

## Arborescence

```
crates/
  takumi-printer/     protocoles et adaptateurs (Flashforge : UDP, TCP, HTTP)
  takumi-gcode/       analyse du G-code (texte, .gcode.3mf), trajets par couche, maillage
  takumi-slicer/      import STL/3MF/OBJ, plateau, profils Adventurer 5M, découpage par Orca
  takumi-simulateur/  imprimante simulée (TCP + HTTP)
  takumi-cli/         outil de diagnostic
  takumi-core/        cœur : surveillance, pilotage, historique, notifications, jumeau, préparation, filaments
  takumi-ui/          application Qt (binaire « takumi »)
docs/                 architecture, étude, protocole, guides
outils/               paquets Debian (takumi, takumi-orca), profils Orca, essais d'interface
ref/                  dépôts de référence, non versionné
```
