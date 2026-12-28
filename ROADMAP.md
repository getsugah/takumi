# Feuille de route de Takumi

Chaque phase est validée par l'utilisateur avant de passer à la suivante.
Légende : ✅ fait · 🔶 en cours · ⬜ à faire.

## Phase 0 — Étude et fondations ✅ (à valider)

- ✅ Étude des protocoles et des projets existants, licences — [docs/ETUDE.md](docs/ETUDE.md)
- ✅ Protocole Adventurer 5M : découverte UDP, TCP 8899 et HTTP 8898 validés en lecture — [docs/PROTOCOLE-AD5M.md](docs/PROTOCOLE-AD5M.md)
- ✅ Intégration OrcaSlicer : découpage sans interface validé
- ✅ Visualisation 3D : Qt Quick 3D validé (rendu matériel, Wayland) ; pont Rust/QML cxx-qt validé
- ✅ Architecture — [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- ✅ Simulateur TCP/HTTP (`takumi-simulateur`)
- ✅ Prototype de communication en lecture seule (`takumi-printer`, `takumi-cli`)
- ✅ Licence AGPL-3.0-or-later ; documents de base

## Phase 1 — Compagnon pour OrcaSlicer (tableau de bord) ✅ (validée le 25/12/2026)

Objectif : remplacer l'onglet Appareil défaillant d'OrcaSlicer, en lecture seule.

1. `takumi-printer` : client HTTP (`/checkCode`, `/product`, `/detail`) typé ; modèle d'état
   unifié HTTP + TCP ; capacités de l'Adventurer 5M ; tests sur réponses réelles et simulateur.
2. `takumi-core` : configuration et code d'accès (0600) ; surveillance adaptative, file de
   commandes, reconnexion, ancienneté des données ; événements ; historique élémentaire
   (début, fin, durée, fichier, résultat déclaré) en SQLite ; journalisation.
3. `takumi-ui` (Qt6/QML) : identité visuelle, thèmes clair et sombre, navigation ;
   - assistant d'ajout : découverte, IP manuelle, explication du code d'accès (mode LAN) ;
   - Accueil : imprimante, état, impression en cours, actions nécessaires ;
   - Imprimante : températures réelles et consignes, graphique historique, état, position,
     fichier, progression (%), couches, temps écoulé et restant, éclairage, alertes, erreurs,
     ancienneté des données ; panneau de diagnostic avancé (valeurs brutes) ;
   - Historique élémentaire ; Paramètres (imprimantes, fréquence d'interrogation, thème) ;
   - premières info-bulles pédagogiques (températures, couches, états, erreurs).
4. Validation : tests automatisés (simulateur, interface sous Weston) puis essai réel sur
   l'Adventurer 5M, y compris pendant une impression lancée depuis Flash Studio ou Orca.

Critère : pendant une impression, Takumi affiche un état juste, à jour, et signale
honnêtement toute information indisponible ou ancienne.

## Phase 2 — Pilotage complet 🟨 (en cours)

Principe : chaque action est confirmée par une personne, vérifiée avant envoi (connexion, état
récent, état compatible, pas d'erreur) et son effet est **observé** ; jamais d'action
automatique. Tests automatisés sur le simulateur uniquement ; essais réels un par un, avec
accord explicite.

1. ✅ Protocole : `/control` (éclairage, pause, reprise, annulation), `/printGcode`,
   `/uploadGcode`, `/gcodeList`, `/gcodeThumb` ; simulateur pilotable et journal des commandes.
2. ✅ Cœur : `takumi_core::pilotage` (confirmation, conditions préalables, effet observé,
   lecture fraîche avant décision) ; `takumi-cli` (option `--confirme` obligatoire).
3. ✅ Interface : carte Commandes, fichiers de l'imprimante avec aperçus, envoi d'un fichier,
   fenêtre de confirmation avec vérifications (plateau vide, filament, mouvements libres) et
   nivellement.
4. 🟨 Essais réels, un par un : éclairage ✅ (aucune lampe montée) → envoi sans impression ✅ → impression d'un
   fichier ✅ → pause / reprise ✅ → annulation ⬜. Relever les états réels (pause, annulation) et
   corriger le simulateur.
5. 🟨 Notifications de bureau ✅ (début, fin, pause, annulation, erreur, connexion perdue, code
   refusé ; réglables) ; historique : impressions lancées par Takumi ⬜.
6. 🟨 Jumeau 3D ✅ sur simulateur : page « Vue 3D », trajets du G-code (`takumi-gcode`) jusqu'à
   la couche en cours, reste en transparence, position de la buse (M114) ; copie locale des
   fichiers envoyés par Takumi (20 dernières) ou fichier ouvert depuis l'ordinateur. À valider
   sur une impression réelle envoyée par Takumi.

## Phase 3 — Slicer autonome 🟨 (en cours)

Principe : préparer une impression sans ouvrir de logiciel tiers. Le découpage est confié au
moteur d'OrcaSlicer 2.5.4 en sous-processus (décision D3), livré par le paquet `takumi-orca`
(moteur réduit à la ligne de commande et profils Adventurer 5M résolus, `outils/paquet-orca.sh`).

1. ✅ `takumi-slicer` : import STL (binaire et texte), OBJ, 3MF (composants, transformations,
   unités, parties externes) ; plateau (position, rotation par axe, échelle, duplication,
   disposition automatique, vérification du volume et des chevauchements) ; profils (3 qualités,
   43 filaments compatibles) et réglages du mode Simple (qualité, filament, remplissage,
   supports, bordure) ; découpage annulable, statistiques et nom de fichier à la manière d'Orca.
2. ✅ Page « Préparer » : plateau 3D, sélection et déplacement à la souris, panneau des objets
   et des réglages, découpage, aperçu des couches avec curseur, envoi (avec ou sans impression,
   confirmation humaine) et enregistrement ; ouverture d'un fichier déjà découpé.
3. ⬜ Vignette du fichier découpé (écran de l'imprimante, cartes des fichiers) : le moteur sans
   affichage n'en produit pas.
4. ⬜ Essai réel : impression d'un modèle découpé par Takumi.
5. ⬜ Mode Avancé (phase 4) : réglages détaillés, profils personnels.

## Phase 4 — Expérience avancée 🟨 (commencée)

1. ✅ Onglet « Filaments » (26/12/2026) : bobines (marque, matière, couleur, profil de découpage
   de base, températures de l'étiquette), bobine en place, restant estimé débité à la fin des
   impressions lancées par Takumi (part imprimée si annulée), journal de consommation ; bobines
   proposées comme filaments dans « Préparer », alerte si le reste ne suffit pas.

Mode Avancé (recherche, différences, restauration), filaments et bobines, assistant de première
utilisation, illustrations, glossaire, Takumi Advisor, diagnostic des impressions ratées,
statistiques.

## Phase 5 — Vidéo ⬜

Webcam V4L2, caméras RTSP/HTTP (la 5M standard n'a pas de caméra), captures, timelapses,
surveillance de la première couche.

## Phase 6 — Service local et Tomo ⬜

`takumi-service`, API locale versionnée, événements, autorisations, interface d'analyse visuelle.

## Phase 7 — Extension ⬜

Autres imprimantes et protocoles, multi-imprimantes, paquets DEB/RPM (AppImage si pertinent),
stabilisation.
