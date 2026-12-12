# Roadmap

## Phase 1 — Foundation
- [x] Cargo workspace and module boundaries
- [x] Validated TOML config, XDG paths, tracing logging (text/JSON)
- [x] Distro, kernel and security-posture detection
- [x] CPU, RAM and session detection
- [x] GPU (DRM sysfs), NVIDIA driver, Vulkan ICDs, NVML sampling
- [x] Per-user daemon and versioned IPC; CLI
- [x] Qt/QML Control Center: Dashboard compiled and rendering live daemon data
- [ ] Remaining Control Center pages
- [ ] CI (GitHub Actions: fmt, clippy, test)
- [ ] Integration tests against a fixture Steam tree

## Phase 2 — Runtime
- [x] Wine / Proton / Steam library detection (pulled forward)
- [x] Map official Proton to Steam internal names (heuristic from folder name)
- [x] Per-game profiles (env vars, DLL overrides, launch options) stored in KProton's own dir
- [x] Launch Steam games via `steam -applaunch`, plus a generated Launch Options string
- [x] Launch non-Steam games via `proton run` with per-game prefixes
- [ ] umu-launcher integration (Steam Linux Runtime container for non-Steam games)
- [ ] Parse binary `appinfo.vdf` (app platform, official tool mapping)
- [ ] Non-Steam library import (Heroic, Lutris, manual)
- [ ] Games page: DLL override + Proton picker in UI
- [x] Shader cache sizes
- [ ] DXVK / VKD3D-Proton version and config diagnostics
- [ ] GE-Proton downloads with sha512 verification

## Phase 3 — Anti-cheat
- [x] File-signature detection: EAC, BattlEye, Vanguard, Javelin, GameGuard, XIGNCODE3
- [x] Check for the Proton EAC (1826330) and BattlEye (1161040) runtimes
- [x] SQLite compatibility DB with migrations, five-state model and evidence precedence
- [x] Developer integration manifest spec v1 (documentation/anticheat-bridge.md)
- [x] Anti-Cheat page; Games page shows compat and anti-cheat status
- [x] Report submission UI (Games page)
- [x] Export/import of reports (ed25519-signed bundles)

## Phase 4 — Kernel research
- [x] PE32/PE32+ analysis (goblin): kind, subsystem, imports/exports, sections, W+X, signature presence, PDB
- [x] Driver model classification (WDM / KMDF / minifilter / NDIS / storage / HID) and Wine builtin detection
- [x] NT import → Linux facility research map with feasibility classes and Wine export coverage
- [x] Linux kernel capability report (config, LSMs, module signing, Yama, KVM/QEMU)
- [x] Kernel Research page
- [ ] Authenticode chain verification
- [ ] Wine stub detection (real implementation vs `__wine_stub`)
- [ ] Isolated experiments run only in VMs (QEMU), never on the host kernel

## Phase 5 — Platform
- [x] Community reports kept separate from verified tests; imported reports are always community
- [x] Automated smoke-test harness; human verification step creates verified reports
- [x] Developer SDK: manifest checker, JSON Schemas, Python client, IPC protocol doc
- [x] Packaging: user install script, RPM spec, PKGBUILD, desktop entry, systemd user unit
- [x] CI workflow (clippy -D warnings, tests, Qt build, offscreen UI smoke)
- [ ] Runtimes, GPU & Performance and Logs pages
- [ ] Community server or federation for report bundles, with a key-trust model
- [ ] umu-launcher integration and non-Steam game DB keys
- [ ] Flatpak: not planned for kprotond, which needs host /proc, /sys and Steam access;
      may be revisited for the UI only
