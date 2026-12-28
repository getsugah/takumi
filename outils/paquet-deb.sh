#!/bin/sh
# Construit le paquet Debian 13 de Takumi (amd64) et le vérifie (lintian, résolution des
# dépendances simulée, avec le paquet takumi-orca s'il est dans le dossier de sortie). Ne publie rien.
# Utilisation : outils/paquet-deb.sh <dossier de sortie> [révision alpha, défaut 1]
set -eu
SORTIE=$1; REV=${2:-1}
ICI=$(cd "$(dirname "$0")/.." && pwd)
cd "$ICI"
if [ -n "$(git status --porcelain)" ]; then
  echo "dépôt modifié : committer avant de construire un paquet" >&2; exit 1
fi
BASE=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
VERSION="$BASE~alpha$REV+git$(git log -1 --format=%cd --date=format:%Y%m%d).$(git rev-parse --short HEAD)"
mkdir -p target/debian "$SORTIE"
{
  echo "takumi ($VERSION) alpha; urgency=low"
  echo
  echo "  * Version de développement $(git rev-parse --short HEAD) :"
  git log -1 --format='    %s'
  echo
  echo " -- getsugah <145899987+getsugah@users.noreply.github.com>  $(git log -1 --format=%cD)"
} > target/debian/changelog
cargo build -q --release -p takumi-cli
cargo deb -q -p takumi-ui --deb-version "$VERSION" -o "$SORTIE/" >/dev/null
DEB="$SORTIE/takumi_${VERSION}_amd64.deb"
lintian --tag-display-limit 0 --suppress-tags no-manual-page "$DEB" || true
# takumi-orca n'est pas dans les dépôts Debian : simulé avec son paquet s'il est dans la sortie.
ORCA_DEB=$(ls "$SORTIE"/takumi-orca_*_amd64.deb 2>/dev/null | sort -V | tail -1 || true)
apt-get install --simulate "$DEB" ${ORCA_DEB:+"$ORCA_DEB"} >/dev/null && echo "dépendances résolues (simulation${ORCA_DEB:+, avec $(basename "$ORCA_DEB")})"
echo "$DEB"
