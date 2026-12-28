# Takumi (匠)

*[Version française](README.md)*

A native Linux application to prepare, slice, control and monitor a 3D printer, designed for
beginners without holding back experienced users. Licence: AGPL-3.0-or-later.

Supported printer: **Flashforge Adventurer 5M** (local network, no cloud).

**Status: alpha.** The user interface is in **French** for now. See [ROADMAP.md](ROADMAP.md)
(French).

![Prepare: layer preview after slicing](docs/captures/preparer.jpg)

## Installation

Packages for the latest version are in the
[Releases](https://github.com/getsugah/takumi/releases): install `takumi-orca` (slicing
engine and profiles), then `takumi`.

```sh
# Debian 13 / recent Ubuntu
sudo apt install ./takumi-orca_*_amd64.deb ./takumi_*_amd64.deb
# Fedora
sudo dnf install ./takumi-orca-*.x86_64.rpm ./takumi-*.x86_64.rpm
```

On first launch, the assistant finds the printer on the local network and asks for its access
code ("Printer ID", in the network settings on the printer's screen; depending on the
firmware, enable "LAN only" mode first).

## Features

- **Home and Printer**: dashboard (temperatures, current job, explained alerts), confirmed
  commands (pause, resume, cancel, clear the end-of-print message, light), files stored on the
  printer, sending a sliced file.
- **Prepare**: import STL, 3MF or OBJ, 3D build plate (move, rotate, scale, duplicate,
  arrange), simple settings (quality, filament, infill, supports, brim), slicing with the
  OrcaSlicer engine, layer-by-layer preview, warnings in plain language.
- **3D view**: live twin of the current print, built from its G-code.
- **Filaments**: spools (brand, colour, profile, temperatures from the label), remaining
  filament estimated and deducted at the end of each print started from Takumi.
- **History** and **desktop notifications**.
- Contextual help for every technical term; no telemetry, no account.

Safety: no print, heating or command without explicit confirmation; the printer's state is
checked before every action. See [SECURITY.md](SECURITY.md) (French).

| Home | 3D view (live twin of the print) |
|---|---|
| ![Home](docs/captures/accueil.jpg) | ![3D view (live twin of the print)](docs/captures/vue3d.jpg) |
| **Printer** | **Filaments** |
| ![Printer](docs/captures/imprimante.jpg) | ![Filaments](docs/captures/filaments.jpg) |

## Repository layout

| Path | Role |
|------|------|
| `crates/takumi-printer` | UDP discovery, TCP 8899 and HTTP 8898 clients, control, upload |
| `crates/takumi-gcode` | G-code analysis, toolpath meshes (3D twin, layer preview) |
| `crates/takumi-slicer` | STL/3MF/OBJ import, build plate, Adventurer 5M profiles, OrcaSlicer slicing |
| `crates/takumi-core` | core: monitoring, control, history, notifications, preparation, filaments |
| `crates/takumi-ui` | Qt 6 / QML application (`takumi`) |
| `crates/takumi-cli` | diagnostic tool `takumi-cli` |
| `crates/takumi-simulateur` | simulated Adventurer 5M (TCP + HTTP) for tests |
| `outils/` | packaging (deb, rpm, `takumi-orca`), Orca profiles, headless UI tests |

The protocol notes ([docs/PROTOCOLE-AD5M.md](docs/PROTOCOLE-AD5M.md)) distinguish what was
validated on a real printer from what is only documented or assumed.

## Building

Debian 13: `cargo` / `rustc` ≥ 1.85, `qt6-base-dev`, `qt6-declarative-dev`,
`qt6-quick3d-dev`, `qt6-wayland-dev`.

```sh
cargo build
cargo test
target/debug/takumi
```

Slicing uses the OrcaSlicer 2.5.4 engine and its Adventurer 5M profiles, shipped in the
`takumi-orca` package (built by `outils/paquet-orca.sh` from the official AppImage). Outside
the package, set `TAKUMI_ORCA` (executable) and `TAKUMI_PROFILS` (profiles directory).

Packages:

```sh
outils/paquet-deb.sh <dir> <revision>                    # takumi (.deb, Debian 13)
outils/paquet-orca.sh <AppImage> <profiles> <dir>        # takumi-orca (.deb)
outils/paquet-rpm.sh <dir> <revision>                    # takumi and takumi-orca (.rpm, Fedora, in podman)
```

Headless UI test (Weston headless, simulator, PNG screenshots):

```sh
outils/essai-interface.sh /tmp/takumi-test impression
```

Simulator and diagnostic tool (read-only commands never move, heat or print):

```sh
target/debug/takumi-simulateur --scenario impression --vitesse 60
target/debug/takumi-cli surveiller --ip 127.0.0.1 --port 18899
```

## Licence

AGPL-3.0-or-later, see [LICENSE](LICENSE). Takumi is not affiliated with Flashforge. The
`takumi-orca` package redistributes OrcaSlicer (AGPL-3.0), see [docs/LICENCES.md](docs/LICENCES.md).
