# KProton Anti-Cheat Bridge — Developer Integration (spec v1)

The Anti-Cheat Bridge lets game developers and anti-cheat vendors state **officially** how a
game supports Linux. KProton then shows players accurate information instead of guesses.
It is an information channel. It does not enable, emulate or bypass anything.

## Status model
| Status | Meaning |
|---|---|
| `fully_supported` | Online play with anti-cheat works on Linux/Proton |
| `supported_with_developer_configuration` | Works once the developer enables vendor support for the title |
| `partially_supported` | Some modes work (e.g. offline/menus); others are blocked |
| `unsupported` | Anti-cheat-enforced play does not work on Linux |
| `unknown` | No evidence |

Each status is shown together with its **basis**. Evidence is applied in this order, highest
first: verified test, then developer manifest, then community report, then vendor
architecture, then none. Lower-precedence evidence never overrides higher.

## `kproton-anticheat.toml`
Place this file in the game's install root (next to the main executable).

```toml
spec_version = 1

[[entries]]
anticheat = "easy_anti_cheat"      # easy_anti_cheat | battleye | riot_vanguard | ea_javelin | nprotect_game_guard | xigncode3 | vac | ricochet
status = "fully_supported"
mode = "proton_runtime"            # proton_runtime | native_linux | server_side | not_enforced_on_linux | blocked
required_steam_runtime = 1826330   # optional: Proton EasyAntiCheat Runtime
min_proton = "9.0"                 # optional
reference_url = "https://example.com/linux-support"   # optional, https only
notes = "Enabled for all regions since 2026-03."      # optional
```

Validation rules:
- Unknown keys are rejected.
- `mode = "blocked"` requires `status = "unsupported"`.
- The file must be 64 KiB or smaller.

KProton displays a manifest as a *developer declaration*. It is never shown as a verified test.

## What vendors would need to provide for kernel-level anti-cheat
Products such as Riot Vanguard and other kernel-level systems depend on a Windows kernel
driver. They also depend on Windows platform attestation: Secure Boot and TPM state, plus
kernel callbacks. Wine runs in user mode and cannot load Windows drivers, and translating
the NT kernel API would not give vendors the trust guarantees they require. A legitimate
Linux path needs the vendor to supply one or more of:
1. A signed Linux kernel module or eBPF/LSM-based monitor that the vendor maintains,
   distributed through distro packages so that Secure Boot keeps working.
2. Remote attestation built on the Linux integrity stack (TPM 2.0, IMA, measured boot)
   in place of Windows-only signals.
3. A user-mode client inside the Proton runtime, as EAC and BattlEye already ship.
4. A server-side detection model that doesn't depend on a client kernel component.

KProton's role is to detect, document and report status through this manifest. A future
runtime IPC channel (spec v2) could let a vendor's Linux component report health to the
player-facing UI.

## Not file-detectable
- **VAC**: built into the game and server side.
- **RICOCHET**: its components ship inside the game binaries and are server side.

Their status can only come from database entries or a developer manifest.
