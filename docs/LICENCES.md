# Licences et dépendances

Takumi est distribué sous **GNU AGPL-3.0-or-later** (fichier `LICENSE`).

## Composants utilisés

| Composant | Usage | Licence | Remarque |
|-----------|-------|---------|----------|
| tokio | réseau asynchrone | MIT | |
| thiserror | erreurs | MIT ou Apache-2.0 | |
| serde, serde_json, toml | JSON, configuration | MIT ou Apache-2.0 | |
| reqwest (sans TLS) | client HTTP local, envoi multipart | MIT ou Apache-2.0 | |
| rusqlite (SQLite intégré) | historique | MIT ; SQLite : domaine public | |
| base64 | miniatures, en-têtes | MIT ou Apache-2.0 | |
| tracing, tracing-subscriber | journal | MIT | |
| notify-rust (zbus) | notifications de bureau (D-Bus) | MIT ou Apache-2.0 | |
| zip (deflate) | lecture des .gcode.3mf et des 3MF | MIT | |
| roxmltree | lecture des modèles 3MF (XML) | MIT ou Apache-2.0 | |
| cxx, cxx-qt 0.10 | pont Rust/QML | MIT ou Apache-2.0 | intégré (phase 1) |
| Qt 6 Base, Declarative | interface | LGPL-3.0 (paquets Debian) | liaison dynamique |
| Qt Quick 3D | visualisation 3D (phase 3) | GPL-3.0 | compatible AGPL-3.0 (art. 13) |
| OrcaSlicer 2.5.4 | moteur de découpage (paquet `takumi-orca`) | AGPL-3.0 | programme séparé, binaire officiel non modifié et réduit ; sources correspondantes : étiquette v2.5.4 du dépôt OrcaSlicer (indiquée dans le paquet) |
| Profils OrcaSlicer | profils d'imprimantes et de filaments | AGPL-3.0 | conserver l'attribution |

## Travaux dont Takumi s'inspire

| Projet | Licence | Ce qui est repris |
|--------|---------|-------------------|
| ff-5mp-api-ts (GhostTypes) | ISC | connaissance du protocole (commandes, champs, découverte) réécrite en Rust ; mention conservée ci-dessous |
| FlashForgeUI-Electron (Parallel-7) | MIT | aucune ligne de code ; documentation consultée (appairage, mode LAN) |
| flashforge-api-docs, 5m-interface | aucune licence | consultation seulement, aucun code repris |

### Mention ISC — ff-5mp-api-ts

Le dépôt déclare la licence ISC dans `package.json` (auteur : GhostTypes) ; texte standard :

> Copyright (c) GhostTypes.
> Permission to use, copy, modify, and/or distribute this software for any purpose with or
> without fee is hereby granted, provided that the above copyright notice and this permission
> notice appear in all copies.
