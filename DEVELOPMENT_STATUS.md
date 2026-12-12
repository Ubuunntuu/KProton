# Development Status — 2026-12-12

| Component | State | Tested how |
|---|---|---|
| core (config/paths/logging) | Working | 3 unit tests |
| system-integration | Working | 6 unit tests on fixtures, manual run on Nobara 44 |
| graphics | Working | 3 unit tests (fake sysfs), manual run: RTX 3070, 620.70.06, NVML sample OK |
| runtime | Working (detection only) | 8 unit tests; manual run found GE-Proton11-14, Wine 11.22 Staging, CS2 |
| ipc + kprotond | Working | 3 protocol tests; manual round trip, version-mismatch rejection, socket perms checked |
| kproton CLI | Working | manual |
| desktop (Qt/QML) | Dashboard working; other pages not implemented | Built with Qt 6 on Nobara; offscreen render via `--screenshot` showed live daemon data |
| anti-cheat bridge | Not started | |
| compatibility DB | Not started | |
| kernel research | Not started | |
| game launching | Not started | |

## Known limitations
- Official Valve Proton builds are reported by folder name. Steam's internal tool name
  (for example `proton_9`) is not resolved yet.
- Vulkan status means "ICD manifests are installed", not "a device works". Running a live
  `vulkaninfo` probe is planned as an explicit diagnostic.
- GPU temperature, utilisation and VRAM come from NVML on NVIDIA only. AMD hwmon and Intel
  metrics are not implemented yet.
- Non-Steam games (Heroic, Lutris, manual installs) are not detected yet.
- The `perf` request blocks for 200 ms to compute CPU usage from two samples.
