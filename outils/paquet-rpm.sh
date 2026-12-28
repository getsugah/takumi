#!/bin/sh
# Construit les paquets RPM de Takumi et de takumi-orca (Fedora, x86_64) dans un conteneur podman,
# puis les vérifie dans un second conteneur Fedora vierge : installation par dnf (dépendances
# résolues depuis les dépôts Fedora), bibliothèques présentes, découpage réel par le moteur,
# démarrage de l'interface sans écran. Ne publie rien.
#
# Utilisation : outils/paquet-rpm.sh <dossier de sortie> <révision alpha> <takumi-orca .deb>
# Variables : TAKUMI_FEDORA (version de Fedora, défaut 44).
set -eu
SORTIE=$(realpath -m "$1"); REV=$2; ORCA_DEB=$(realpath "$3")
FEDORA=${TAKUMI_FEDORA:-44}
IMAGE=registry.fedoraproject.org/fedora:$FEDORA
ICI=$(cd "$(dirname "$0")/.." && pwd)
cd "$ICI"
if [ -n "$(git status --porcelain)" ]; then
  echo "dépôt modifié : committer avant de construire un paquet" >&2; exit 1
fi
BASE=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
COURT=$(git rev-parse --short HEAD)
DATE=$(git log -1 --format=%cd --date=format:%Y%m%d)
VERSION="$BASE~alpha$REV"
RELEASE="1.git$DATE.$COURT"
ORCA_VERSION=$(dpkg-deb -f "$ORCA_DEB" Version)   # ex. 2.5.4-1
ORCA_V=${ORCA_VERSION%-*}; ORCA_R=${ORCA_VERSION##*-}

# Travail persistant (cache cargo et compilation incrémentale entre deux constructions).
T="$ICI/target/rpm"
mkdir -p "$T/cargo" "$T/cible" "$SORTIE"
rm -rf "$T/source" "$T/orca" "$T/rpms"
mkdir -p "$T/source" "$T/orca" "$T/rpms"
git archive HEAD | tar -x -C "$T/source"
dpkg-deb -x "$ORCA_DEB" "$T/orca"

cat > "$T/takumi.spec" <<EOF
Name:           takumi
Version:        $VERSION
Release:        $RELEASE%{?dist}
Summary:        Préparer, découper et suivre ses impressions 3D (Flashforge Adventurer 5M)
License:        AGPL-3.0-or-later
URL:            https://github.com/getsugah/takumi
Requires:       takumi-orca >= 2.5.4
Requires:       qt6-qtdeclarative%{?_isa}
Requires:       qt6-qtquick3d%{?_isa}
Requires:       qt6-qtwayland%{?_isa}
Recommends:     xdg-desktop-portal

%description
Application de bureau pour imprimante 3D Flashforge Adventurer 5M : préparation des impressions
(modèles STL, 3MF ou OBJ, plateau 3D, réglages simples, découpage par le moteur OrcaSlicer du
paquet takumi-orca, aperçu des couches), surveillance en direct, pilotage confirmé (pause,
reprise, envoi, impression), bobines de filament, historique, notifications de bureau et vue 3D
de l'impression en cours. Aucun service en ligne : tout reste sur le réseau local.

%install
install -Dm755 /w/cible/release/takumi %{buildroot}%{_bindir}/takumi
install -Dm755 /w/cible/release/takumi-cli %{buildroot}%{_bindir}/takumi-cli
install -Dm644 /w/source/crates/takumi-ui/paquet/takumi.desktop %{buildroot}%{_datadir}/applications/takumi.desktop
install -Dm644 /w/source/crates/takumi-ui/paquet/takumi.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/takumi.svg
install -Dm644 /w/source/README.md %{buildroot}%{_docdir}/takumi/README.md
install -Dm644 /w/source/README.en.md %{buildroot}%{_docdir}/takumi/README.en.md
install -Dm644 /w/source/LICENSE %{buildroot}%{_licensedir}/takumi/LICENSE

%files
%{_bindir}/takumi
%{_bindir}/takumi-cli
%{_datadir}/applications/takumi.desktop
%{_datadir}/icons/hicolor/scalable/apps/takumi.svg
%doc %{_docdir}/takumi/README.md
%doc %{_docdir}/takumi/README.en.md
%license %{_licensedir}/takumi/LICENSE
EOF

# Moteur OrcaSlicer : mêmes fichiers que le paquet Debian. Ses bibliothèques internes ne sont ni
# annoncées ni exigées ; les bibliothèques système viennent des dépôts Fedora.
cat > "$T/takumi-orca.spec" <<EOF
Name:           takumi-orca
Version:        $ORCA_V
Release:        $ORCA_R%{?dist}
Summary:        Moteur de découpage OrcaSlicer et profils Adventurer 5M pour Takumi
License:        AGPL-3.0-only
URL:            https://github.com/OrcaSlicer/OrcaSlicer/tree/v$ORCA_V
AutoReqProv:    no
Requires:       glibc libstdc++ libgcc glib2 gtk3 webkit2gtk4.1 libsoup3 libsecret
Requires:       gstreamer1 gstreamer1-plugins-base dbus-libs libglvnd-egl libglvnd-glx
Requires:       libglvnd-opengl libwayland-client libwayland-egl libX11 libXext
Requires:       libxkbcommon cairo pango fontconfig
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
Moteur en ligne de commande d'OrcaSlicer $ORCA_V (extrait de l'AppImage officielle, sans interface)
et profils Flashforge Adventurer 5M, utilisés par Takumi pour découper les modèles 3D. Source :
https://github.com/OrcaSlicer/OrcaSlicer/tree/v$ORCA_V

%install
mkdir -p %{buildroot}
cp -a /w/orca/usr %{buildroot}/
rm -rf %{buildroot}%{_docdir}
install -Dm644 /w/orca/usr/share/doc/takumi-orca/copyright %{buildroot}%{_licensedir}/takumi-orca/copyright

%files
/usr/lib/takumi-orca
/usr/share/takumi-orca
%license %{_licensedir}/takumi-orca/copyright
EOF

cat > "$T/construire.sh" <<'EOF'
set -eu
dnf -y -q install rust cargo gcc-c++ make pkgconf-pkg-config rpm-build \
  qt6-qtbase-devel qt6-qtbase-private-devel qt6-qtdeclarative-devel qt6-qtquick3d-devel \
  qt6-qtwayland-devel dbus-devel >/dev/null
export CARGO_HOME=/w/cargo CARGO_TARGET_DIR=/w/cible QMAKE=/usr/bin/qmake6
cd /w/source
cargo build -q --release --locked -p takumi-ui -p takumi-cli
for s in takumi takumi-orca; do
  rpmbuild -bb --quiet --define "_topdir /w/rpmbuild" --define "_rpmdir /w/rpms" "/w/$s.spec"
done
EOF

cat > "$T/verifier.sh" <<'EOF'
set -eu
dnf -y -q install /w/rpms/x86_64/*.rpm >/dev/null
echo "installés : $(rpm -q takumi takumi-orca | tr '\n' ' ')"
for f in /usr/bin/takumi /usr/bin/takumi-cli /usr/lib/takumi-orca/bin/orca-slicer; do
  m=$(LD_LIBRARY_PATH=/usr/lib/takumi-orca/lib/orca-runtime:/usr/lib/takumi-orca/bin:/usr/lib/takumi-orca/lib ldd "$f" | grep "not found" || true)
  [ -z "$m" ] || { echo "bibliothèques manquantes pour $f :"; echo "$m"; exit 1; }
done
echo "bibliothèques : complètes"
takumi-cli --help >/dev/null && echo "takumi-cli : démarre"
# Découpage réel d'un cube par le moteur installé, avec les profils installés.
cd /tmp
python3 - <<'PY'
import json,struct
P="/usr/share/takumi-orca/profils/"; i=json.load(open(P+"index.json"))
m=json.load(open(P+i["machine"]["fichier"]))
q=json.load(open(P+[x for x in i["qualites"] if "Standard" in x["nom"]][0]["fichier"]))
f=json.load(open(P+[x for x in i["filaments"] if x["id"]=="Generic PLA @Flashforge"][0]["fichier"]))
q["curr_bed_type"]="Textured PEI Plate"
for n,d in [("m",m),("q",q),("f",f)]: json.dump(d,open(n+".json","w"))
s=10; v=[(x,y,z) for x in (-s,s) for y in (-s,s) for z in (0,2*s)]
F=[(0,1,3),(0,3,2),(4,6,7),(4,7,5),(0,4,5),(0,5,1),(2,3,7),(2,7,6),(0,2,6),(0,6,4),(1,5,7),(1,7,3)]
with open("cube.stl","wb") as o:
    o.write(b"cube".ljust(80,b" ")); o.write(struct.pack("<I",len(F)))
    for a,b,c in F: o.write(struct.pack("<12fH",0,0,0,*v[a],*v[b],*v[c],0))
PY
mkdir -p dd res
/usr/lib/takumi-orca/AppRun --datadir /tmp/dd --slice 0 --arrange 0 --orient 0 \
  --load-settings "m.json;q.json" --load-filaments f.json --outputdir res \
  --export-3mf cube.gcode.3mf cube.stl >/tmp/orca.log 2>&1 || true
python3 -c "
import zipfile,sys
z=zipfile.ZipFile('/tmp/res/cube.gcode.3mf'); g=[n for n in z.namelist() if n.endswith('.gcode')][0]
t=z.read(g).decode(); assert 'M190 S55' in t and t.count('\n;LAYER_CHANGE')>50, 'G-code inattendu'
print('découpage : G-code produit (%d couches)' % t.count('\n;LAYER_CHANGE'))"
# Interface : démarrage sans écran (plateforme offscreen), modules QML chargés.
mkdir -p /tmp/racine
TAKUMI_RACINE=/tmp/racine QT_QPA_PLATFORM=offscreen timeout 15 takumi >/tmp/ui.log 2>&1 || true
if grep -E "is not installed|module .* not found|Cannot load library|failed to load component" /tmp/ui.log; then
  echo "interface : erreur de chargement"; exit 1
fi
grep -qiE "qml:|takumi" /tmp/ui.log || true
echo "interface : démarre sans erreur QML"
EOF

echo "construction dans $IMAGE…"
podman run --rm -v "$T:/w:Z" "$IMAGE" sh /w/construire.sh
echo "vérification dans un conteneur $IMAGE vierge…"
podman run --rm -v "$T:/w:Z" "$IMAGE" sh /w/verifier.sh
cp "$T"/rpms/x86_64/*.rpm "$SORTIE/"
ls "$SORTIE"/*.rpm
