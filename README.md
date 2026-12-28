# Takumi (匠)

*[English version](README.en.md)*

Application native Linux de préparation, de découpage, de pilotage et de surveillance
d'imprimantes 3D, pensée pour les débutants sans brider les utilisateurs expérimentés.
Licence : AGPL-3.0-or-later.

Imprimante prise en charge : **Flashforge Adventurer 5M** (réseau local, sans cloud).

**État : version alpha.** Phases 0 et 1 terminées ; phase 2 (pilotage), phase 3 (préparation et
découpage) et phase 4 (expérience avancée) en cours. Voir [ROADMAP.md](ROADMAP.md).

![Préparer : aperçu des couches après découpage](docs/captures/preparer.jpg)

## Installation

Paquets de la dernière version dans les
[Releases](https://github.com/getsugah/takumi/releases) : installer `takumi-orca` (moteur de
découpage et profils) puis `takumi`.

```sh
# Debian 13 / Ubuntu récente
sudo apt install ./takumi-orca_*_amd64.deb ./takumi_*_amd64.deb
# Fedora
sudo dnf install ./takumi-orca-*.x86_64.rpm ./takumi-*.x86_64.rpm
```

Au premier lancement, l'assistant trouve l'imprimante sur le réseau local et demande son code
d'accès (« Printer ID », dans les réglages réseau de l'écran de l'imprimante ; selon le
firmware, activer d'abord le mode « réseau local uniquement »).

## Fonctions

- **Accueil et Imprimante** : tableau de bord (températures, impression en cours, alertes
  expliquées), commandes confirmées (pause, reprise, annulation, validation de la fin
  d'impression, éclairage), fichiers de l'imprimante, envoi d'un fichier découpé.
- **Préparer** : import STL, 3MF ou OBJ, plateau 3D (déplacer, tourner, mettre à l'échelle,
  dupliquer, disposer), réglages simples (qualité, filament, remplissage, supports, bordure),
  découpage par le moteur d'OrcaSlicer, aperçu couche par couche, avertissements en français.
- **Vue 3D** : jumeau de l'impression en cours, construit à partir du G-code.
- **Filaments** : bobines (marque, couleur, profil, températures de l'étiquette), restant
  estimé et décompté à la fin des impressions lancées par Takumi.
- **Historique** et **notifications de bureau**.
- Aide contextuelle sur chaque terme technique ; aucune télémétrie, aucun compte.

Sécurité : aucune impression, chauffe ou commande sans confirmation explicite ; vérification de
l'état de l'imprimante avant chaque action. Voir [SECURITY.md](SECURITY.md).

| Accueil | Vue 3D (jumeau de l'impression en cours) |
|---|---|
| ![Accueil](docs/captures/accueil.jpg) | ![Vue 3D (jumeau de l'impression en cours)](docs/captures/vue3d.jpg) |
| **Imprimante** | **Filaments** |
| ![Imprimante](docs/captures/imprimante.jpg) | ![Filaments](docs/captures/filaments.jpg) |

## Documentation

| Document | Contenu |
|----------|---------|
| [ROADMAP.md](ROADMAP.md) | phases et état d'avancement |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | architecture et décisions techniques |
| [docs/ETUDE.md](docs/ETUDE.md) | étude préalable : projets existants, moteur de découpage |
| [docs/PROTOCOLE-AD5M.md](docs/PROTOCOLE-AD5M.md) | protocole de l'Adventurer 5M : validé, documenté, supposé |
| [docs/LICENCES.md](docs/LICENCES.md) | licences et dépendances |
| [SECURITY.md](SECURITY.md) | règles de sécurité |
| [AGENTS.md](AGENTS.md) | consignes pour les assistants de développement |
| [CHANGELOG.md](CHANGELOG.md) | journal des modifications |

## Contenu

| Élément | Rôle |
|---------|------|
| `crates/takumi-printer` | découverte UDP, clients TCP 8899 et HTTP 8898, pilotage, envoi |
| `crates/takumi-gcode` | analyse du G-code, maillage des trajets (jumeau 3D, aperçu des couches) |
| `crates/takumi-slicer` | import STL/3MF/OBJ, plateau, profils Adventurer 5M, découpage par OrcaSlicer |
| `crates/takumi-core` | cœur : surveillance, pilotage, historique, notifications, préparation |
| `crates/takumi-ui` | application Qt 6 / QML (`takumi`) |
| `crates/takumi-cli` | outil de diagnostic `takumi-cli` |
| `crates/takumi-simulateur` | Adventurer 5M simulée (TCP + HTTP) pour les tests |
| `outils/` | paquets Debian (`takumi`, `takumi-orca`), profils Orca, essais d'interface |
| `ref/` | dépôts de référence de l'étude (non versionné) |

## Construire et tester

Prérequis Debian 13 : `cargo` / `rustc` ≥ 1.85, `qt6-base-dev`, `qt6-declarative-dev`,
`qt6-quick3d-dev`, `qt6-wayland-dev`.

Le découpage utilise le moteur d'OrcaSlicer 2.5.4 et ses profils Adventurer 5M, fournis par le
paquet `takumi-orca` (construit par `outils/paquet-orca.sh` à partir de l'AppImage officielle).
Hors paquet : variables `TAKUMI_ORCA` (exécutable) et `TAKUMI_PROFILS` (dossier des profils).

```sh
cargo build
cargo test
```

## Application

```sh
target/debug/takumi
```

Au premier lancement, l'assistant recherche l'imprimante sur le réseau (ou accepte son adresse
IP) et demande son code d'accès (« Printer ID »), conservé hors de la configuration.
Journal détaillé : `TAKUMI_JOURNAL=info`.
Données isolées pour un essai : `TAKUMI_RACINE=<dossier>`.

Essai de l'interface sans écran (Weston headless, simulateur, captures PNG) :

```sh
outils/essai-interface.sh /tmp/takumi-essai impression   # ou : aucune, repos, erreur…
```

## Paquets Debian

```sh
outils/paquet-deb.sh <dossier> <révision>          # takumi
outils/paquet-orca.sh <AppImage> <profils> <dossier>   # takumi-orca
```

## Outil de diagnostic

Les commandes de lecture ne provoquent ni mouvement, ni chauffe, ni impression ; les commandes
qui agissent sur l'imprimante exigent l'option `--confirme`.

```sh
target/debug/takumi-cli decouvrir
export TAKUMI_IMPRIMANTE=192.168.1.79   # ou --ip à chaque commande
target/debug/takumi-cli tout
target/debug/takumi-cli surveiller --intervalle 5
target/debug/takumi-cli etat --brut
```

## Simulateur

```sh
target/debug/takumi-simulateur --scenario impression --vitesse 60
target/debug/takumi-cli surveiller --ip 127.0.0.1 --port 18899
```

Scénarios : `repos` (réponses réelles), `impression`, `terminee`, `erreur`, `coupure`,
`incomplete`, `muette`. Les scénarios autres que `repos` sont synthétiques.
