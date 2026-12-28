#!/bin/sh
# Essai de l'interface sans écran : Weston « headless » (rendu GPU), simulateur, captures PNG.
# Aucune imprimante réelle n'est contactée.
# JUMEAU=<fichier découpé> : copie locale du fichier « imprimé » par le simulateur (vue 3D).
# FILAMENTS=<filaments.json> : inventaire des bobines.
# MODELES=<a.stl:b.3mf> : modèles placés sur le plateau de « Préparer » ; DECOUPER=1 : découpés
#   (moteur désigné par TAKUMI_ORCA et TAKUMI_PROFILS s'il n'est pas installé).
# Utilisation : [VITESSE=20] [JUMEAU=...] outils/essai-interface.sh <dossier de sortie absolu> [scénario du simulateur | aucune]
#   aucune : première utilisation (pas d'imprimante enregistrée).
set -eu
SORTIE=$1; SCENARIO=${2:-impression}
ICI=$(cd "$(dirname "$0")/.." && pwd)
cd "$ICI"
cargo build -q -p takumi-ui -p takumi-simulateur
rm -rf "$SORTIE"; mkdir -p "$SORTIE/racine/config" "$SORTIE/captures"

PIDS=""
fin() { for p in $PIDS; do kill "$p" 2>/dev/null || true; done; }
trap fin EXIT INT TERM

if [ "$SCENARIO" != aucune ]; then
  ./target/debug/takumi-simulateur --scenario "$SCENARIO" --vitesse "${VITESSE:-20}" \
    --tcp 127.0.0.1:28899 --http 127.0.0.1:28898 > "$SORTIE/simulateur.log" 2>&1 &
  PIDS="$PIDS $!"
  cat > "$SORTIE/racine/config/takumi.toml" <<EOF
version = 1
[interface]
theme = "clair"
[[imprimantes]]
numero_serie = "SNADV50000001"
nom = "Adventurer 5M (simulateur)"
modele = "Flashforge Adventurer 5M"
hote = "127.0.0.1"
port_http = 28898
port_tcp = 28899
EOF
  # Code d'accès par défaut du simulateur (pas un secret réel).
  printf '[codes_acces]\nSNADV50000001 = "0000abcd"\n' > "$SORTIE/racine/config/secrets.toml"
  chmod 600 "$SORTIE/racine/config/secrets.toml"
  if [ -n "${FILAMENTS:-}" ]; then
    mkdir -p "$SORTIE/racine/donnees"
    cp "$FILAMENTS" "$SORTIE/racine/donnees/filaments.json"
  fi
  if [ -n "${JUMEAU:-}" ]; then
    mkdir -p "$SORTIE/racine/donnees/fichiers"
    cp "$JUMEAU" "$SORTIE/racine/donnees/fichiers/cube-simulation.gcode.3mf"
  fi
fi

SOCKET="takumi-essai-$$"
weston --backend=headless --renderer=gl --width=1240 --height=820 --socket="$SOCKET" \
  > "$SORTIE/weston.log" 2>&1 &
PIDS="$PIDS $!"
sleep 2

# Le simulateur a 20 × la vitesse réelle ; on laisse le graphique se remplir un peu.
sleep 6
if [ -n "${MODELES:-}" ]; then export TAKUMI_ESSAI_MODELES="$MODELES"; fi
if [ -n "${DECOUPER:-}" ]; then export TAKUMI_ESSAI_DECOUPER=1; fi
TAKUMI_RACINE="$SORTIE/racine" TAKUMI_CAPTURE="$SORTIE/captures" TAKUMI_JOURNAL=info \
  WAYLAND_DISPLAY="$SOCKET" QT_QPA_PLATFORM=wayland \
  timeout 60 ./target/debug/takumi > "$SORTIE/takumi.log" 2>&1 || { echo "échec, voir $SORTIE/takumi.log"; exit 1; }
ls "$SORTIE/captures"
