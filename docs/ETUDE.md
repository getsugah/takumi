# Takumi — Étude préalable (phase 1)

Date : 25/12/2026. Poste : Kaji (Debian 13). Imprimante : Adventurer 5M, firmware v5.2.1.
Détail du protocole : [PROTOCOLE-AD5M.md](PROTOCOLE-AD5M.md). Décisions : [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. Projets existants

| Projet | Licence | Activité | Intérêt pour Takumi | Réutilisation |
|--------|---------|----------|---------------------|---------------|
| [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer) | AGPL-3.0 | très active (v2.5.4, 14/12/2026) | moteur de découpage, profils Flashforge | **moteur appelé en ligne de commande** + profils JSON |
| [Orca-Flashforge](https://github.com/FlashForge/Orca-Flashforge) (Flash Studio) | AGPL-3.0, greffon réseau `libFlashNetwork.so` propriétaire | active (16/12/2026) | profils identiques à Orca ; réseau via un greffon fermé | aucune ; sert de référence de comportement |
| [ff-5mp-api-ts](https://gitlab.com/GhostTypes/ff-5mp-api-ts) (`@ghosttypes/ff-api` 3.0.0) | ISC | active | **référence la plus complète** du protocole (TCP, HTTP, découverte), tests | logique reprise et réécrite en Rust, avec mention ISC |
| [FlashForgeUI-Electron](https://github.com/Parallel-7/FlashForgeUI-Electron) | MIT | active (20/11/2026) | interface de pilotage basée sur ff-api | idées d'ergonomie ; pas de code (Electron exclu) |
| [flashforge-api-docs](https://gitlab.com/parallel-7/flashforge-api-docs) | aucune licence indiquée | active ; le dépôt GitHub est figé, le wiki GitLab est vide en clonage | description OpenAPI des points d'accès HTTP 5M | consultation seulement |
| [5m-interface](https://github.com/yahya-tamur/5m-interface) | aucune licence | faible (12/2025) | petit serveur Python TCP 8899 | consultation seulement (code non réutilisable) |
| flashforge_ad5m_klipper_mod (xblax) | GPL-3.0 | 09/2025 | remplace le firmware | **hors périmètre** (modification du firmware exclue) |

Les faits techniques (ports, commandes, formats) ne sont pas protégés ; le code des projets sans
licence n'est ni copié ni adapté.

## 2. Moteur de découpage

### Essai réalisé — validé

OrcaSlicer 2.5.4 (AppImage officielle, extraite) découpe **sans affichage** (ni `DISPLAY` ni
Wayland) un cube de 20 mm avec les profils « Flashforge Adventurer 5M 0.4 Nozzle »,
« 0.20mm Standard @Flashforge AD5M 0.4 Nozzle » et « Flashforge PLA Basic » :

- durée : 0,6 s ; code de retour 0 ; `result.json` : « Success. » ;
- G-code : 100 couches, 12 min 4 s estimées, 3,68 g, `M190 S55` / `M109 S220` ;
- `.gcode.3mf` produit avec G-code, MD5, vignettes, statistiques par plateau (JSON).

Reproduction : `outils/essai-decoupe.sh <AppRun> <resources/profiles> <sortie>`.

Options utiles de la ligne de commande : `--slice`, `--arrange`, `--orient`, `--repetitions`,
`--scale`, `--rotate*`, `--repair`, `--inspect-mesh` (JSON), `--info`, `--export-statistics`,
`--pipe` (progression), `--strict`, `--skip-objects`, `--export-3mf`, `--min-save`.

### Constats

1. **Profils** : Orca 2.5 livre ses profils dans un format d'archive propre (`.opc`, en-tête
   `ZCRO`). Les profils JSON sources du dépôt Orca (`resources/profiles/Flashforge`) restent
   utilisables ; ils héritent les uns des autres (`inherits`) et doivent être résolus avant
   d'être passés en ligne de commande (`outils/orca-aplatir-profil.py`).
2. **Dépendance WebKitGTK** : le binaire refuse de démarrer, même en ligne de commande, sans
   `libwebkit2gtk-4.1` sur l'hôte (paquet Debian `libwebkit2gtk-4.1-0`, installé sur Kaji).
   Cela ne concerne pas l'interface de Takumi, mais c'est une dépendance d'exécution.
3. **Taille** : AppImage de 191 Mo.

### Options comparées

| Option | Avantages | Inconvénients |
|--------|-----------|---------------|
| **A. Orca en sous-processus (CLI)** | validé ; mises à jour par simple remplacement du binaire ; isolation des plantages ; aucune compilation C++ | dépendance WebKitGTK ; 191 Mo ; profils à préparer ; pas d'accès direct aux structures internes |
| B. Lier libslic3r (FFI C++) | contrôle fin, aperçu en mémoire | compilation lourde (Boost, CGAL, OpenVDB, TBB…) ; API interne instable ; Takumi devient une œuvre dérivée AGPL au sens strict ; maintenance élevée |
| C. Compiler notre propre Orca minimal | supprime WebKitGTK et l'interface | Orca ne prévoit pas de construction sans interface ; travail important à chaque version |

**Recommandation : option A**, derrière une interface `Takumi Slicer` interchangeable, avec une
version d'Orca épinglée et testée. L'aperçu des couches se fera en lisant le G-code produit
(Takumi Viewer). Réévaluer l'option C si la dépendance WebKitGTK pose problème au déploiement.

## 3. Licences

- OrcaSlicer et ses profils : **AGPL-3.0**. Distribuer Orca avec Takumi oblige à fournir son
  code source correspondant (version épinglée) et sa licence.
- ff-5mp-api-ts : ISC — portage autorisé avec conservation de la mention de copyright.
- **Décision à prendre** : la licence de Takumi. L'AGPL-3.0 est la plus simple et la plus sûre
  vis-à-vis d'Orca et de ses profils ; une licence différente reste possible avec l'option A
  (programmes séparés), mais demande plus de vigilance.

## 4. Architecture proposée (à valider)

Un seul exécutable graphique, un cœur Rust en bibliothèques, Orca en sous-processus :

| Composant | Forme | Rôle |
|-----------|-------|------|
| `takumi-printer` | crate Rust | protocoles imprimantes ; adaptateur Flashforge (TCP + HTTP + UDP) — **prototype réalisé** |
| `takumi-profiles` | crate Rust | import et résolution des profils Orca ; profils « usage » de Takumi |
| `takumi-slicer` | crate Rust | pilotage d'Orca : fichiers temporaires, progression (`--pipe`), résultats |
| `takumi-gcode` | crate Rust | lecture du G-code / `.gcode.3mf` pour l'aperçu et les statistiques |
| `takumi-core` | crate Rust | projet, historique, conseils, état de l'application |
| `takumi-ui` | Qt6/QML (Qt Quick 3D) + pont Rust (cxx-qt) | interface ; Wayland natif |
| `takumi-cli` | binaire | diagnostic et tests — **prototype réalisé** |

Pas de service séparé tant qu'il n'y a qu'une interface : il pourra être ajouté au-dessus de
`takumi-core` (surveillance en arrière-plan, accès distant). Paquets nécessaires sur Debian 13 :
`qt6-declarative-dev`, `qt6-quick3d-dev`, `qt6-wayland-dev` (installés sur Kaji) ; à valider
pour Fedora.

## 5. Risques et points ouverts

1. ~~Code d'accès HTTP~~ : résolu (« Printer ID » de l'écran) ; lecture HTTP validée, buse 0,4 mm confirmée.
2. Conflit possible avec Flash Studio ou Orca connectés en même temps (connexion de contrôle
   unique sur TCP) : à vérifier.
3. Sens de `~M27` et des états pendant une impression : à relever lors d'une vraie impression.
4. Acceptation du `.gcode.3mf` produit par Orca officiel (et non Flash Studio) : à vérifier.
5. Exclusion d'objets : aucune commande connue sur le firmware d'origine.
6. Évolution du protocole avec les mises à jour du firmware : tests de non-régression sur
   réponses enregistrées (déjà en place pour les lectures).

## 6. Étape suivante proposée

1. ✅ Lire l'état HTTP (`/detail`, `/product`) avec le code d'accès — fait.
2. Avec ton accord explicite : envoi du cube d'essai et impression accompagnée, pour valider
   l'envoi, le démarrage, `~M27` en cours d'impression, pause / reprise / annulation.
3. Squelette `takumi-slicer` + `takumi-profiles` autour de l'essai validé.
