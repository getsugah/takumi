# AGENTS.md — Takumi

Instructions propres à ce projet ; elles complètent les règles générales de `~/Dev/AGENTS.md`.

## Contexte

- Application Linux d'impression 3D, Rust + Qt6/QML (cxx-qt), licence AGPL-3.0-or-later.
- Lire avant d'intervenir : `ROADMAP.md`, `docs/ARCHITECTURE.md`, `docs/PROTOCOLE-AD5M.md`.
- Imprimante de référence : Flashforge Adventurer 5M, firmware v5.2.1, sur le réseau local.
  Son adresse n'est jamais codée en dur (`--ip`, `TAKUMI_IMPRIMANTE`, configuration).
- Une phase de la feuille de route n'est commencée qu'après validation de la précédente.

## Imprimante réelle — règles impératives

- Autorisé sans demander : lectures (`~M115`, `~M105`, `~M119`, `~M114`, `~M27`, découverte
  UDP, HTTP `/checkCode`, `/product`, `/detail`).
- Interdit sans accord explicite de l'utilisateur pour cet essai précis : mouvement, chauffe,
  envoi de fichier, impression, pause, reprise, annulation, éclairage, toute écriture.
- Jamais : commande non documentée, modification du firmware, contournement d'une protection.
- Les tests automatisés utilisent `takumi-simulateur`, jamais l'imprimante réelle.

## Secrets

- Le code d'accès de l'imprimante ne doit apparaître ni dans le dépôt, ni dans les journaux,
  ni dans les messages de commit. Le simulateur utilise un code factice (`0000abcd`).

## Développement

- `cargo test` et `cargo clippy --all-targets` doivent passer sans avertissement.
- Logique métier dans les crates sans Qt ; QML uniquement pour la présentation.
- Toute réponse nouvelle de l'imprimante est enregistrée dans
  `crates/takumi-printer/tests/donnees/` et couverte par un test.
- Distinguer dans le code et la documentation : validé, documenté, supposé, indisponible.
- Tests d'interface : Weston sans écran (`weston --backend=headless --renderer=gl`), jamais
  sur la session graphique de l'utilisateur sans son accord.
- Textes en français naturel ; le terme technique anglais accompagne le libellé.
- Mettre à jour `CHANGELOG.md` et la documentation concernée avec chaque changement notable.
