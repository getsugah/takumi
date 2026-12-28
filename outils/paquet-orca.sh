#!/bin/sh
# Construit le paquet Debian 13 « takumi-orca » (amd64) : moteur de découpage OrcaSlicer, sans
# son interface, et profils Adventurer 5M préparés pour Takumi. Ne publie rien.
#
# Le moteur vient de l'AppImage officielle d'OrcaSlicer (empreinte épinglée ci-dessous), réduite
# au strict nécessaire pour découper en ligne de commande. Les profils viennent des sources JSON
# d'OrcaSlicer à la même version (dossier resources/profiles de l'étiquette v$ORCA).
#
# Utilisation : outils/paquet-orca.sh <OrcaSlicer.AppImage> <resources/profiles v$ORCA> <sortie> [révision]
set -eu
ORCA=2.5.4
EMPREINTE=aea86c5739040cec064a9e39b60ed3ac2eaa9e8955d2f5a72a2dc021cb91f594
SOURCE=https://github.com/OrcaSlicer/OrcaSlicer/releases/tag/v$ORCA
APPIMAGE=$(realpath "$1"); PROFILS=$(realpath "$2"); SORTIE=$3; REV=${4:-1}
ICI=$(cd "$(dirname "$0")/.." && pwd)
VERSION="$ORCA-$REV"
PAQUET=takumi-orca

echo "$EMPREINTE  $APPIMAGE" | sha256sum -c --quiet - || { echo "AppImage inattendue (empreinte différente de la v$ORCA épinglée)" >&2; exit 1; }
TRAVAIL=$(mktemp -d)
trap 'rm -rf "$TRAVAIL"' EXIT
( cd "$TRAVAIL" && "$APPIMAGE" --appimage-extract >/dev/null )
S=$TRAVAIL/squashfs-root
R=$TRAVAIL/racine
L=$R/usr/lib/$PAQUET
mkdir -p "$L/lib" "$L/resources/profiles" "$R/usr/share/$PAQUET" "$R/usr/share/doc/$PAQUET" "$R/DEBIAN"

# Moteur : binaire, lanceurs et bibliothèques embarquées. Sans Python, ni ressources de
# l'interface (images, polices, traductions, aide, assistants, profils d'autres marques).
cp -a "$S/AppRun" "$S/libexec" "$S/bin" "$L/"
for x in "$S"/lib/*; do [ "$(basename "$x")" = python ] || cp -a "$x" "$L/lib/"; done
for x in "$S"/resources/*; do
  case "$(basename "$x")" in
    hms|i18n|tools|web|handy_models|calib|tooltip|Icon.icns|fonts|images|textures|profiles) ;;
    *) cp -a "$x" "$L/resources/" ;;
  esac
done
cp -a "$S/resources/profiles/blacklist.json" "$L/resources/profiles/" 2>/dev/null || true
strip --strip-unneeded "$L/bin/orca-slicer"
find "$L" -name '*.so*' -type f -exec strip --strip-unneeded {} + 2>/dev/null || true

# Profils Adventurer 5M résolus.
python3 -I "$ICI/outils/orca-profils-ad5m.py" "$PROFILS" "$ORCA" "$R/usr/share/$PAQUET/profils"
chmod -R u+rwX,go+rX,go-w "$R/usr"

# Documentation, licence et origine des sources (AGPL-3.0 : sources correspondantes publiées
# par le projet OrcaSlicer à l'étiquette v$ORCA).
cat > "$R/usr/share/doc/$PAQUET/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: OrcaSlicer
Upstream-Contact: https://github.com/OrcaSlicer/OrcaSlicer
Source: https://github.com/OrcaSlicer/OrcaSlicer/tree/v$ORCA
Comment: Binaire officiel non modifié (AppImage Linux de $SOURCE,
 SHA-256 $EMPREINTE),
 réduit aux fichiers nécessaires au découpage en ligne de commande. Les sources
 correspondantes sont celles de l'étiquette v$ORCA du dépôt OrcaSlicer. Les
 profils de /usr/share/$PAQUET/profils sont les profils Flashforge du même dépôt,
 résolus par outils/orca-profils-ad5m.py de Takumi.

Files: *
Copyright: OrcaSlicer contributors, SoftFever, Bambu Lab, Prusa Research, Alessandro Ranellucci
License: AGPL-3.0-only
 Voir /usr/share/common-licenses/AGPL-3 si présent, ou
 https://www.gnu.org/licenses/agpl-3.0.html
EOF
{
  echo "$PAQUET ($VERSION) alpha; urgency=low"
  echo
  echo "  * Moteur OrcaSlicer $ORCA pour Takumi, profils Adventurer 5M."
  echo
  echo " -- getsugah <145899987+getsugah@users.noreply.github.com>  $(date -R)"
} | gzip -9n > "$R/usr/share/doc/$PAQUET/changelog.Debian.gz"

chmod -R u+rwX,go+rX,go-w "$R/usr"
find "$L/lib" -name '*.so*' -type f -exec chmod 0644 {} +
TAILLE=$(du -sk "$R/usr" | cut -f1)
cat > "$R/DEBIAN/control" <<EOF
Package: $PAQUET
Version: $VERSION
Architecture: amd64
Maintainer: getsugah <145899987+getsugah@users.noreply.github.com>
Installed-Size: $TAILLE
Depends: libc6, libstdc++6, libgcc-s1, libglib2.0-0t64, libgtk-3-0t64, libwebkit2gtk-4.1-0, libjavascriptcoregtk-4.1-0, libsoup-3.0-0, libsecret-1-0, libgstreamer1.0-0, libgstreamer-plugins-base1.0-0, libdbus-1-3, libegl1, libgl1, libglx0, libopengl0, libwayland-client0, libwayland-egl1, libx11-6, libxext6, libxkbcommon0, libcairo2, libpango-1.0-0, libfontconfig1
Section: graphics
Priority: optional
Homepage: https://github.com/OrcaSlicer/OrcaSlicer
Description: moteur de découpage OrcaSlicer pour Takumi
 Moteur de découpage OrcaSlicer $ORCA, sans son interface, utilisé par Takumi
 pour préparer les impressions (Adventurer 5M). Contient aussi les profils
 Flashforge de l'Adventurer 5M (buse 0,4 mm) : qualités et filaments.
 .
 Ce paquet n'installe aucune application à lancer : Takumi l'appelle en
 arrière-plan.
EOF

mkdir -p "$SORTIE"
DEB="$SORTIE/${PAQUET}_${VERSION}_amd64.deb"
dpkg-deb --root-owner-group -Zxz --build "$R" "$DEB" >/dev/null
# Écarts attendus pour un binaire tiers embarquant ses bibliothèques.
lintian --tag-display-limit 0 --suppress-tags embedded-library,shared-library-lacks-prerequisites,unstripped-binary-or-object,binary-without-manpage,no-manual-page,shlib-without-versioned-soname,package-name-doesnt-match-sonames,non-dev-pkg-with-shlib-symlink,sharedobject-in-library-directory-missing-soname,hardening-no-fortify-functions,hardening-no-pie,hardening-no-bindnow,hardening-no-relro,spelling-error-in-binary,executable-in-usr-lib,library-not-linked-against-libc,custom-library-search-path,package-contains-vcs-control-file,binary-has-unneeded-section,lacks-ldconfig-trigger,initial-upload-closes-no-bugs,extended-description-contains-empty-paragraph,repeated-path-segment,package-installs-ieee-data,font-in-non-font-package,elevated-privileges,unknown-field "$DEB" | sort | uniq -c | sort -rn | head -20 || true
apt-get install --simulate "$DEB" >/dev/null && echo "dépendances résolues (simulation)"
du -h "$DEB" | cut -f1
echo "$DEB"
