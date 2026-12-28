#!/bin/sh
# Essai de découpe sans interface avec OrcaSlicer et les profils Adventurer 5M 0,4 mm.
# Utilisation : outils/essai-decoupe.sh <orca-slicer AppRun> <profils Orca (resources/profiles)> <dossier de sortie>
# Les chemins doivent être absolus (Orca est lancé depuis le dossier de sortie, où il écrit son journal).
set -eu
ORCA=$1; PROFILS=$2; SORTIE=$3
ICI=$(dirname "$0")
mkdir -p "$SORTIE"
python3 -I "$ICI/orca-aplatir-profil.py" "$PROFILS" machine  "Flashforge Adventurer 5M 0.4 Nozzle" "$SORTIE/machine.json"
python3 -I "$ICI/orca-aplatir-profil.py" "$PROFILS" process  "0.20mm Standard @Flashforge AD5M 0.4 Nozzle" "$SORTIE/process.json"
python3 -I "$ICI/orca-aplatir-profil.py" "$PROFILS" filament "Flashforge PLA Basic" "$SORTIE/filament.json"
python3 -I "$ICI/cube-stl.py" "$SORTIE/cube.stl"
(cd "$SORTIE" && "$ORCA" --datadir "$SORTIE/donnees" --slice 0 --arrange 1 --orient 1 --export-statistics \
  --load-settings "$SORTIE/machine.json;$SORTIE/process.json" --load-filaments "$SORTIE/filament.json" \
  --outputdir "$SORTIE/resultat" --export-3mf cube.gcode.3mf "$SORTIE/cube.stl" > "$SORTIE/orca.log" 2>&1)
grep -E "^; (estimated printing time \(normal mode\)|total filament used \[g\]|total layers count)" "$SORTIE/resultat/plate_1.gcode"
