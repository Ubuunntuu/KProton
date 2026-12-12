# Development Status — 2026-12-12 (Phase 5 in progress)

| Component | State | Tested how |
|---|---|---|
| core (config/paths/logging) | Working | 3 unit tests |
| system-integration | Working | 6 unit tests on fixtures, manual run on Nobara 44 |
| graphics | Working | 3 unit tests (fake sysfs), manual run: RTX 3070, 620.70.06, NVML sample OK |
| runtime: detection | Working | unit tests; manual run found GE-Proton11-14, Wine 11.22 Staging, CS2 |
| runtime: profiles | Working | validation, store round-trip and invalid-file tests; CLI import on real system |
| runtime: launch | Working (see limitations) | plan tests; execution test; non-Steam launch through a stand-in Proton script checked prefix/env |
| runtime: shader caches | Working (read-only sizes) | unit test; real run: CS2 9.7 GiB, NVIDIA GLCache, Mesa cache |
| ipc + kprotond | Working | 3 protocol tests; manual round trip, version-mismatch rejection, socket perms checked |
| kproton CLI | Working | manual |
| desktop (Qt/QML) | Dashboard, Games, Anti-Cheat and Kernel Research pages working; Runtimes, GPU & Performance and Logs not implemented | Built with Qt 6 on Nobara; offscreen render via `--screenshot` showed live daemon data |
| anti-cheat bridge: detection | Working (file signatures) | unit tests incl. symlink/depth limits; real scan of CS2 (3262 entries, ~10 ms); fake EAC/Vanguard library |
| anti-cheat bridge: manifest + assessment | Working | precedence, validation and manifest-only tests; end-to-end via CLI |
| compatibility DB (SQLite) | Working, ships empty, schema v2 | v1→v2 upgrade test, newer-schema refusal, SQL CHECK + trigger tests |
| smoke-test harness | Working | unit tests with real processes (PID and SteamAppId discovery, early exit, never-started); end-to-end via a fake `steam` executable |
| run verification | Working | one verification per run; the log must exist |
| signed report bundles | Working | export/import round trip, dedup, tamper detection, own-bundle refusal, key permissions |
| developer SDK | Manifest checker, JSON Schemas (drift-tested), Python client, protocol doc | Python client tested against the daemon |
| packaging | install script tested into a scratch prefix; RPM spec; PKGBUILD (untested: no Arch system); CI workflow (not yet run on GitHub) | |
| kernel research: PE analysis | Working (static) | unit + mutation tests (2,000 corrupted inputs, no panic); integration test over all 47 Wine/Proton .sys builtins |
| kernel research: NT→Linux map | Working (research classification) | unit tests; 100% Wine-export coverage of Wine's own drivers |
| kernel research: Linux capabilities | Working | manual: Nobara config, LSMs, sig enforce, KVM/QEMU |
| kernel research: VM experiments | Not started | |

## Known limitations
- **Smoke tests only show that a game started and stayed running.** They don't test gameplay
  or online play. Non-Steam runs are logged but not recorded in the DB, which is keyed by
  Steam app id.
- **Imported reports are always treated as unverified community data.** A signature
  identifies the key that signed a bundle; it doesn't mean the data is trustworthy. There is
  no key-trust model or shared server yet.
- **rustfmt is not installed in the dev environment,** so the code has not been
  auto-formatted and CI does not check formatting yet.
- **Embedded Authenticode signatures are detected, not verified.** Certificate-chain
  validation is not implemented.
- **The NT → Linux feasibility classes are documented judgements, not test results.** The
  UI labels them as research.
- **Wine-export coverage is an upper bound,** because exports may be stubs.
- **Anti-cheat signatures are filename-based.** A renamed or relocated component won't be
  detected. VAC and RICOCHET are not file-detectable at all.
- **EAC/BattlEye status stays `unknown` without evidence.** The files cannot show whether a
  developer enabled Proton support.
- **Vanguard is marked `unsupported` from its documented architecture, not a per-game test.**
  The UI labels it that way.
- **There is no community server.** Reports are shared as signed bundle files.
- **Steam games and profile env:** `steam -applaunch` does not forward KProton's
  environment. KProton generates the equivalent Steam "Launch Options" string for you to
  paste. It deliberately does not edit Steam's `localconfig.vdf`.
- **Non-Steam games run Proton outside the Steam Linux Runtime container.** Planned fix:
  umu-launcher integration. Real Windows games have not been launched through this path yet;
  only a stand-in Proton script was used.
- **App platform (native vs Windows) is not detected.** Steam keeps it in the binary
  `appinfo.vdf`, which isn't parsed yet. For example, CS2 is native Linux.
- No dependency management (winetricks/protontricks) or DXVK/VKD3D version diagnostics yet.
- Profile editing in the UI covers env, args, NVAPI, WineD3D and DXVK HUD. DLL overrides
  and the Proton path can only be set by importing a TOML file (`kproton profile-import`).
- Official Valve Proton builds are reported by folder name. Steam's internal tool name
  (for example `proton_9`) is not resolved yet.
- Vulkan status means "ICD manifests are installed", not "a device works". Running a live
  `vulkaninfo` probe is planned as an explicit diagnostic.
- GPU temperature, utilisation and VRAM come from NVML on NVIDIA only. AMD hwmon and Intel
  metrics are not implemented yet.
- Non-Steam games (Heroic, Lutris, manual installs) are not detected yet.
- The `perf` request blocks for 200 ms to compute CPU usage from two samples.
