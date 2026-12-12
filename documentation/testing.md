# Testing

| Layer | Where | Runs in CI |
|---|---|---|
| Unit tests (parsers, validation, assessment, DB, harness) | `cargo test` in each crate | yes |
| Integration: real Wine/Proton drivers | `crates/kernel-research/tests/wine_drivers.rs` (skips without Wine) | skips |
| Protocol/schema drift | `kproton-ipc::published_schemas_are_current` | yes |
| Database migrations | upgrade-from-v1, newer-schema refusal, SQL CHECKs and triggers | yes |
| Parser robustness | 2,000-mutation PE test, bounded VDF depth, frame limits | yes |
| UI smoke | offscreen render of every page (`--page N --screenshot`) | yes |
| Game smoke tests | `kproton test <profile> [secs]`, run by you on real games | no |

## Testing without risking your system
- Every component runs unprivileged. No test needs root, and none loads kernel modules or
  changes system settings.
- Point KProton at a scratch environment with `XDG_DATA_HOME`, `XDG_STATE_HOME` and
  `XDG_CONFIG_HOME`. A fake Steam library can be added through `extra_steam_roots` in the
  scratch `config.toml`. All end-to-end checks in this repository's history were done this
  way.
- The Steam launch path can be exercised without Steam by putting a fake `steam`
  executable on `PATH`. It must start a process with `SteamAppId=<appid>` in its
  environment, which is what the real client does.
- Driver analysis is static, so analysing any `.sys` file is safe. Anything that executes
  driver code is reserved for a VM (not implemented).

## From smoke test to verified report
1. `kproton test steam-<appid> 120` launches the game and records a **run**, with a JSON log
   of the environment, launch plan, timings and memory/GPU samples. A run is evidence; it is
   not a claim.
2. You check what actually happened, then run
   `kproton verify <run_id> <status> "<what you tested>"`. This creates a `verified_test`
   report linked to the run and its log. Each run can be verified once.
3. A passing smoke test only shows that the game started and kept running. It says nothing
   about online play, anti-cheat or gameplay, so choose the status accordingly.

## Debugging the Control Center
- `KPROTON_IPC_DEBUG=1` traces every request and response on stderr.
- `KPROTON_NO_AUTOSTART=1` stops the app from starting `kprotond`.
- `KPROTON_SCREENSHOT_DELAY_MS` and `--size WxH` control screenshot capture.
