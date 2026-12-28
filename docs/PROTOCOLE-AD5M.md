# Protocole réseau de la Flashforge Adventurer 5M

Imprimante de référence : Adventurer 5M, firmware **v5.2.1**, firmware d'origine.
Relevés effectués le 25/12/2026 depuis Kaji (Debian 13), imprimante au repos.

Légende du statut :

- **Validé** : testé sur l'imprimante de référence.
- **Documenté** : décrit par `ff-5mp-api-ts` (ISC) ou `flashforge-api-docs`, non testé ici.
- **Supposé** : déduit, sans source fiable.
- **Indisponible** : absent ou impossible avec le firmware d'origine.

## Ports

| Port | Protocole | Usage | Statut |
|------|-----------|-------|--------|
| 8899/TCP | texte `~Mxxx` | lecture d'état, G-code, commandes de travail | ouvert, validé |
| 8898/TCP | HTTP JSON | API moderne (état, envoi, travail, éclairage) | lecture validée avec le code d'accès |
| 48899/UDP | découverte (diffusion) | réponse de 320 octets | validé |
| 19000/UDP | découverte (multidiffusion 225.0.0.9) | même réponse | validé |
| 80/TCP | — | refusé | validé (fermé) |
| 8080/TCP | flux caméra MJPEG (5M Pro) | — | fermé : la 5M standard n'a pas de caméra |

## Découverte UDP — validé

Envoyer un datagramme **vide** à `255.255.255.255:48899`, à l'adresse de diffusion du réseau
(ex. `192.168.1.255:48899`) ou à `225.0.0.9:19000`. L'imprimante répond depuis le port visé
par un paquet de 320 octets. Disposition détaillée dans
`crates/takumi-printer/src/flashforge/decouverte.rs`.

Contient : nom, port de commande (8899), port HTTP (8898), identifiants fabricant / produit
(0x2B71 / 0x0023), type de produit (0x5A02), code d'état (0 au repos, signification à établir),
numéro de série et, à l'octet 0x118, la version du firmware (« 5.2.1 », non lue par ff-api).

La découverte ne fournit **pas** le code d'accès nécessaire à l'API HTTP.

## TCP 8899 — commandes de lecture : validé

Une commande par ligne, préfixée par `~`, terminée par `\r\n`. Réponse :
`CMD Mxxx Received.`, lignes de données, puis `ok`, chaque ligne terminée par `\r\n`.
Aucune authentification n'est demandée pour la lecture. La connexion peut rester ouverte pour
enchaîner les commandes (validé sur trois cycles de surveillance successifs).

| Commande | Contenu | Statut |
|----------|---------|--------|
| `~M115` | modèle, nom, firmware, n° de série, volume `X: 220 Y: 220 Z: 220`, `Tool Count`, MAC | validé |
| `~M105` | `T0:22.5/0.0 T1:0.0/0.0 B:21.4/0.0` (actuelle/consigne) ; `T1` annoncé malgré une seule extrudeuse | validé |
| `~M119` | butées, `MachineStatus`, `MoveMode`, `Status: S L J F`, `LED`, `CurrentFile` | validé (repos) |
| `~M114` | `X Y Z A B` | validé |
| `~M27` | `SD printing byte 0/100`, `Layer: 0/0` | validé (repos) ; sens pendant une impression à vérifier |

`MachineStatus` : seul `READY` est observé. `BUILDING_FROM_SD`, `BUILDING_COMPLETED`, `PAUSED`,
`BUSY` sont documentés. Les indicateurs `S`, `L`, `J`, `F` et les valeurs de butées ne sont pas
interprétés.

## TCP 8899 — autres commandes : documenté, non testé

| Fonction | Commande | Remarque |
|----------|----------|----------|
| Session de contrôle | `~M601 S1` / `~M602` | une seule connexion de contrôle à la fois |
| Maintien de connexion | `~M27` toutes les 5 s | pratique d'ff-api |
| Arrêt d'urgence | `~M112` | |
| Origine des axes | `~G28` | mouvement |
| Températures | `~M104 S…`, `~M140 S…` | chauffe |
| Éclairage | `~M146 r255 g255 b255 F0` / `r0 g0 b0` | |
| Fichiers locaux | `~M661` (réponse en deux temps) | |
| Vignette | `~M662 <fichier>` (binaire) | |
| Envoi (ancien) | `~M28 <taille> 0:/user/<fichier>` … `~M29` | conçu pour les anciens modèles |
| Lancer / pause / reprise / arrêt | `~M23 0:/user/<fichier>`, `~M25`, `~M24`, `~M26` | |

## HTTP 8898 — lecture validée

Requêtes `POST` en JSON, avec `serialNumber` et `checkCode` dans le corps (ou en en-têtes pour
l'envoi). Un code faux donne `{"code":1,"message":"Access code is different"}` ; le bon code
donne `{"code":0,"message":"Success"}`.

**Code d'accès** : 8 caractères hexadécimaux affichés sur l'écran de l'imprimante sous le nom
« Printer ID », dans les réglages réseau, au même endroit que l'option « mode LAN uniquement »
(d'après le wiki de FlashForgeUI). Générer un nouveau code invalide l'ancien. Il ne figure ni
dans la découverte UDP ni dans les réponses TCP.

Validé le 25/12/2026, imprimante au repos (réponses complètes dans
`crates/takumi-printer/tests/donnees/http-*.json`) :

- `/checkCode` : `code 0`.
- `/product` : `lightCtrlState 1`, `nozzleTempCtrlState 1`, `platformTempCtrlState 1`,
  `chamberTempCtrlState 0`, `internalFanCtrlState 0`, `externalFanCtrlState 0`.
- `/detail` : `status "ready"`, `firmwareVersion "5.2.1"`, **`nozzleModel "0.4mm"`**
  (buse 0,4 mm confirmée), `nozzleCnt 1`, `measure "220X220X220"`, `rightTemp` (buse, 22,8 °C)
  et `rightTargetTemp`, `platTemp` / `platTargetTemp`, `printProgress`, `printLayer` /
  `targetPrintLayer`, `printDuration`, `estimatedTime`, `printFileName`, `errorCode` (vide),
  `lightStatus "open"`, `doorStatus "close"`, `camera false`, `remainingDiskSpace 5.04`
  (unité supposée : Go), `cumulativeFilament 13.71` (unité supposée : m),
  `cumulativePrintTime 158` (unité supposée : min), `autoShutdown "open"`, `tvoc 0`.

Sens documenté par ff-api, non encore observé : `printProgress` est une fraction de 0 à 1,
`estimatedTime` et `printDuration` sont en secondes ; `status` peut valoir `heating`,
`printing`, `pausing`, `pause`, `canceling`, `cancel`, `completed`, `error`, `busy`,
`calibrate_doing`, `downloading`…

| Point d'accès | Rôle |
|---------------|------|
| `/checkCode` | vérifie le couple n° de série / code |
| `/detail` | état détaillé |
| `/product` | capacités de l'appareil |
| `/control` | commandes : `lightControl_cmd`, `jobCtl_cmd`, `printerCtl_cmd`, `temperatureCtl_cmd`, `circulateCtl_cmd`, `streamCtrl_cmd`… |
| `/uploadGcode` | envoi multipart (`gcodeFile`) ; en-têtes `fileSize`, `printNow`, `levelingBeforePrint`, et pour les firmwares récents `flowCalibration`, `useMatlStation`, `gcodeToolCnt`, `materialMappings` |
| `/printGcode` | lance un fichier déjà présent |
| `/gcodeList`, `/gcodeThumb` | fichiers récents, vignettes |

ff-api conditionne les en-têtes supplémentaires au « firmware 3.1.3 et suivants » de la
famille 5M ; l'imprimante annonce v5.2.1 : le comportement exact reste à vérifier.

## Fonctions recherchées : synthèse

| Fonction | Statut | Voie |
|----------|--------|------|
| Découverte réseau | validé | UDP 48899 / 19000 |
| Lecture d'état | validé | HTTP `/detail` (complet) et TCP 8899 |
| Transfert de fichier | documenté | HTTP `/uploadGcode` |
| Format `.gcode.3mf` | produit par Orca (validé) ; accepté par l'imprimante : à vérifier | HTTP |
| Démarrage | documenté | `printNow` ou `/printGcode` |
| Pause, reprise, annulation | documenté | HTTP `jobCtl_cmd` ou TCP `M25/M24/M26` |
| Nivellement avant impression | documenté | en-tête `levelingBeforePrint` |
| Calibration du débit | documenté (firmwares récents) | en-tête `flowCalibration` |
| Éclairage | documenté | HTTP `lightControl_cmd` ou TCP `M146` |
| Erreurs | partiellement documenté | codes HTTP, champs de `/detail` |
| Vidéo | indisponible sur la 5M standard | MJPEG `:8080/?action=stream` sur 5M Pro |
| Exclusion d'objets | indisponible connu sur firmware d'origine (supposé) | aucune commande trouvée |
| Stockage de l'imprimante | documenté | `/gcodeList`, `~M661`, `~M662` |

## Observations pendant une impression réelle (25/12/2026, firmware 5.2.1)

Impression de 60 couches envoyée par OrcaSlicer 2.5.4 (`/uploadGcode`, `printNow`), nivellement
automatique activé. Relevés `/detail` toutes les 5 s.

- `status` passe à `printing` dès l'acceptation du fichier, pendant la chauffe et le
  nivellement (≈ 7 min) ; `printProgress`, `printLayer` et `printDuration` restent à 0.
- Séquence observée : plateau vers 60 °C ; buse à 220 °C (nettoyage), ventilateur à 100 %,
  buse à 120 °C pendant le palpage ; retour à 220 °C, plateau ramené à 50 °C, puis impression.
- `estimatedTime` est le temps **restant** (décroissant) ; `printDuration` ne compte que
  l'impression effective (487 s ici).
- `completed` reste affiché **jusqu'à ce que l'utilisateur valide le message de fin sur l'écran** (≈ 5 s le 1er essai, 3 min 26 s le 2e), puis `ready` avec compteurs à zéro. Équivalent distant probable : `/control` `stateCtrl_cmd {action: setClearPlatform}` (ff-5mp-api-ts) : utilisé par Takumi (bouton « Valider la fin », et avant une impression confirmée), **pas encore essayé sur la machine réelle**.
- Pendant le nivellement, le port TCP 8899 ne répond plus pendant 2 à 3 min (M114 et M115
  échouent) ; l'API HTTP reste disponible.
- OrcaSlicer : l'onglet Appareil tente `http://<ip>/` (port 80, fermé) — message
  « Connection refused » sans incidence. L'envoi par HTTP 8898 exige numéro de série et code
  d'accès dans la configuration de l'hôte ; sans eux, Orca utilise l'ancien envoi TCP (M28),
  sans effet sur ce firmware.

## Pilotage (phase 2) — état de validation

| Fonction | Requête | Statut |
|---|---|---|
| Liste des fichiers | `POST /gcodeList` → `gcodeList: [noms]`, plus récent d'abord | ✅ validé (lecture, 25/12/2026) |
| Miniature | `POST /gcodeThumb {fileName}` → `imageData` PNG base64 | ✅ validé (lecture, 25/12/2026) |
| Envoi + impression | `POST /uploadGcode` multipart `gcodeFile`, en-têtes `printNow`, `levelingBeforePrint`… | ✅ validé via OrcaSlicer 2.5.4, et par Takumi sans impression (`printNow=false`) le 25/12/2026 : fichier en tête de `/gcodeList`, état inchangé. Un fichier sans miniature reçoit une image générique de l'imprimante |
| Impression d'un fichier présent | `POST /printGcode {fileName, levelingBeforePrint, …}` | ✅ validé (25/12/2026) : `printing` observé en ≈ 15 s, nivellement effectué |
| Éclairage | `/control` `lightControl_cmd {status: open/close}` | ✅ validé (25/12/2026) : `lightStatus` suit la commande en < 0,2 s. **Aucune lumière physique** sur cette imprimante (constaté par l'utilisateur) : l'état est seulement mémorisé par le firmware, bien que `/product` annonce `lightCtrlState: 1` |
| Pause / reprise | `/control` `jobCtl_cmd {jobID: "", action: pause/continue}` | ✅ validé (25/12/2026), voir ci-dessous |
| Annulation | `/control` `jobCtl_cmd {jobID: "", action: cancel}` | ⬜ à valider ; états `canceling`, `cancel` à relever |

Sources : OrcaSlicer 2.5.4 (`Flashforge.cpp`, AGPL), ff-5mp-api-ts (ISC). Les réactions du
simulateur à ces commandes (durées de `pausing` et `cancel`, refus « Printer is busy »,
« File not exist ») sont synthétiques jusqu'aux essais réels.

### Pause et reprise relevées (25/12/2026, couche 6/60)

- Pause : `pausing` ≈ 4 s puis `pause`. La tête part en X −105, Y −105 puis Z 100. **Chauffe de
  la buse coupée** (consigne 0 ; 220 → 186 °C en 30 s), plateau maintenu à 50 °C, ventilateur
  arrêté. `printProgress`, `printLayer`, `printDuration`, `estimatedTime` figés.
- Reprise : `heating` ≈ 20 s (buse réchauffée à 220 °C, tête immobile dans le coin), avec
  **`printLayer` égal au nombre total de couches** pendant cette phase (valeur fantôme), puis
  `printing` à la couche suivante. Le port TCP ne répond pas ≈ 7 s juste avant.
- Aucun nettoyage de buse : un fil de plastique sorti pendant la pause s'est déposé sur l'objet
  (constaté par l'utilisateur, recouvert ensuite par les couches suivantes).

### Impression lancée par Takumi (25/12/2026)

`/printGcode` avec nivellement : `printing` dès 21:34:55 (≈ 2 s après l'envoi), même séquence
de préparation que l'envoi par Orca, 486 s d'impression effective, `completed` à 21:51:52,
`ready` à 21:55:18 après validation du message de fin sur l'écran.

### Cube de test d'usine (`Cube-PLA-Test.gcode`, 26/12/2026)

Lancé par Takumi avec nivellement : préparation 8 min 30 s (plateau 60 °C, buse 120 °C pour le
palpage), première couche à 10:52:10, 251 s d'impression (buse 230 °C, plateau 55 °C),
`completed` à 10:55:58, `ready` 17 s plus tard. **`targetPrintLayer` annonçait 50 couches mais
l'impression s'est terminée à la couche 29 (Z ≈ 10 mm) avec `printProgress` = 1,0** : le nombre
total de couches n'est pas fiable, seule la progression l'est. `estimatedTime` resté à 0 pendant
toute l'impression (temps restant inconnu pour ce fichier).
