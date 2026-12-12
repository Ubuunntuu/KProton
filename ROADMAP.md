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
- [ ] Map official Proton to Steam internal names (`proton_experimental`, …)
- [ ] Per-game profiles (env vars, DLL overrides, launch options) stored in KProton's own dir
- [ ] Launch through `steam://rungameid` for Steam games and `proton run`/`umu-launcher` for
  non-Steam ones. Evaluate umu-launcher for running Proton outside Steam rather than building our own.
- [ ] DXVK / VKD3D-Proton version and config diagnostics, shader cache sizes
- [ ] GE-Proton downloads with sha512 verification

## Phase 3 — Anti-cheat
- [ ] Detect EAC (`EasyAntiCheat/`, `*_EAC.exe`, settings json), BattlEye (`BattlEye/`, `BEService`),
  and known kernel anti-cheat (Vanguard `vgk.sys`, RICOCHET, Javelin) from game files
- [ ] Detect the Steam "Proton EasyAntiCheat Runtime" (appid 1826330) and "Proton BattlEye Runtime" (1161040)
- [ ] SQLite compatibility DB (rusqlite plus migrations) with a five-state support model and evidence on every claim
- [ ] Developer integration spec (documentation/anticheat-bridge.md)

## Phase 4 — Kernel research
- [ ] PE32/PE32+ parser (`goblin` or `object` crate) for `.sys` files: subsystem=NATIVE, imports
  from ntoskrnl.exe/hal.dll/FLTMGR.SYS/WDF01000.sys, signature presence
- [ ] Classify drivers by import set (WDM / KMDF / minifilter / anti-cheat-like)
- [ ] Map NT import → Linux facility table (documented research, not translation)
- [ ] Isolated experiments run only in VMs (QEMU), never on the host kernel

## Phase 5 — Platform
- [ ] Community reports (marked separately from verified tests), automated test harness, SDK, packaging (RPM, AUR, Flatpak)
