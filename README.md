# KProton

KProton is an open-source Linux gaming compatibility platform. It builds on Wine, Proton,
DXVK and VKD3D-Proton and does not replace them. It adds system diagnostics, runtime and
game management, a compatibility database, and tools for researching Windows kernel-driver
compatibility.

> **Status: early Phase 1.** Only the parts listed under "Working" are real. See
> [DEVELOPMENT_STATUS.md](DEVELOPMENT_STATUS.md).

## What KProton will never do
KProton will not bypass, spoof, hide from or weaken anti-cheat, driver signing, Secure Boot
or Linux security features. Anti-cheat support only comes through the vendors' official
Linux/Proton mechanisms. See [SECURITY.md](SECURITY.md).

## Working (tested on Nobara 44, KDE Wayland, RTX 3070)
- `kproton status`: distro, kernel, lockdown, Secure Boot, NTSYNC/futex_waitv/userns/landlock,
  CPU, RAM, session type (Wayland/X11, PipeWire, Flatpak).
- GPU listing from sysfs DRM (NVIDIA/AMD/Intel), the NVIDIA driver version, and the
  installed Vulkan ICD manifests.
- Live NVIDIA metrics through NVML (loaded at runtime; it is optional), plus CPU and RAM usage.
- Steam detection: roots (native, legacy and Flatpak), library folders, installed apps, and
  each game's selected compat tool.
- Proton detection: official Proton, `compatibilitytools.d` (GE-Proton), and user-configured
  directories, including whether DXVK and VKD3D-Proton are bundled.
- Wine detection (`wine --version` for each binary on PATH and in `/opt`).
- Per-game profiles (`kproton profile`, `profile-import`) with strict validation. Profiles
  cannot set `LD_PRELOAD` and similar injection variables.
- Launching (`kproton plan <id>` is a dry run; `kproton launch <id>`), with logs written to
  `~/.local/state/kproton/logs`. See [DEVELOPMENT_STATUS.md](DEVELOPMENT_STATUS.md) for how
  the Steam and non-Steam launch paths differ.
- Shader cache sizes (`kproton caches`).
- Anti-cheat detection and assessment (`kproton anticheat`). Uses a five-state model where
  every status shows its evidence basis. See
  [documentation/anticheat-bridge.md](documentation/anticheat-bridge.md) for the developer
  integration manifest.
- A local SQLite compatibility database, which ships empty. Community reports are added with
  `kproton report <appid> <status> <notes>`. Verified results require a recorded test run
  with a log.
- Windows driver static analysis (`kproton driver <file.sys>`, `kproton drivers <dir>`): PE
  structure, driver model, and the NT → Linux research map. See
  [documentation/kernel-research.md](documentation/kernel-research.md).
- Linux kernel capability report (`kproton kernel`).
- Automated smoke tests (`kproton test`) with human verification (`kproton verify`). See
  [documentation/testing.md](documentation/testing.md).
- Signed report sharing (`kproton export-reports`, `import-reports`). Imported reports are
  always shown as unverified community data.
- Developer SDK: `kproton manifest-check`, JSON Schemas in `documentation/schemas/`, a Python
  client in `sdk/python/`, and [documentation/ipc-protocol.md](documentation/ipc-protocol.md).
- `kprotond`: a per-user daemon on a 0600 Unix socket that rejects connections from other
  users (SO_PEERCRED), using a versioned JSON-lines protocol.

## Not yet working
The Qt/QML Control Center builds. The Dashboard, Games, Anti-Cheat and Kernel Research pages work; the other pages are not built yet.
Anti-cheat detection, the compatibility database, game launching and PE driver analysis are all on the roadmap.

## Install (per user, no root)
```bash
scripts/install.sh            # installs to ~/.local; prints how to enable the user service
```
Packages: `packaging/rpm/kproton.spec` (Fedora/Nobara) and `packaging/arch/PKGBUILD`.

## Build
```bash
cargo build --release
cargo test
./target/release/kproton status
```
Desktop (needs Qt 6.5+ with Quick/QML):
```bash
sudo dnf install qt6-qtdeclarative-devel qt6-qtbase-devel
cmake -S desktop -B desktop/build && cmake --build desktop/build
```

## Layout
| Path | Purpose |
|---|---|
| `crates/core` | Config (validated TOML), XDG paths, structured logging |
| `crates/system-integration` | distro, kernel and hardware detection (procfs/sysfs, no privileges) |
| `crates/graphics` | DRM GPUs, NVIDIA/NVML, Vulkan ICDs |
| `crates/runtime` | VDF parser, Steam, Proton, Wine, profiles, launching, caches |
| `crates/anticheat-bridge` | anti-cheat detection, developer manifest, assessment |
| `crates/compatibility-database` | SQLite schema, migrations, reports |
| `crates/kernel-research` | PE driver analysis, NT→Linux map, kernel capabilities |
| `crates/ipc` | protocol and request handlers |
| `crates/kprotond` | per-user daemon |
| `crates/kproton-cli` | `kproton` CLI |
| `desktop/` | Qt 6 / QML Control Center |
| `documentation/` | architecture and research notes |
| `packaging/` | systemd user unit |

License: GPL-3.0-or-later.
