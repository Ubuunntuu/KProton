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
- [ ] Report submission UI (CLI only today)
- [ ] Export/import of reports (signed bundles) for sharing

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
- [ ] Community reports (marked separately from verified tests), automated test harness, SDK, packaging (RPM, AUR, Flatpak)
