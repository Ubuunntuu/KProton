# kprotond IPC protocol (v1)

| | |
|---|---|
| Transport | Unix stream socket `$XDG_RUNTIME_DIR/kproton/kprotond.sock` (dir 0700, socket 0600) |
| Auth | The peer UID must equal the daemon's UID (SO_PEERCRED). Other users are disconnected. |
| Framing | One UTF-8 JSON object per line, at most 1 MiB per frame |
| Versioning | Every request carries `"v": 1`. A mismatch returns `unsupported_version`. |
| Schemas | [schemas/ipc-request.schema.json](schemas/ipc-request.schema.json), [schemas/ipc-response.schema.json](schemas/ipc-response.schema.json) |

```jsonc
// request
{"v":1,"id":7,"method":"anti_cheat","params":{"appid":730}}
// success
{"v":1,"id":7,"ok":{"result":{...}}}
// failure
{"v":1,"id":7,"error":{"code":"internal","message":"Steam app 730 is not installed"}}
```

Error codes: `bad_request`, `unsupported_version`, `frame_too_large`, `internal`.

## Methods
| Method | Params | Side effects |
|---|---|---|
| `ping`, `system_report`, `graphics_report`, `runtimes`, `games`, `perf_sample`, `shader_caches`, `kernel_capabilities` | — | none |
| `profiles`, `get_profile` | `id` | none |
| `save_profile` / `delete_profile` | `profile` / `id` | writes KProton's profile dir |
| `plan_launch` | `id` | none (dry run) |
| `launch` | `id` | **starts a game**; send only on explicit user action |
| `anti_cheat` / `anti_cheat_all` | `appid` / — | none (reads game files) |
| `compat_reports`, `test_runs` | `appid` | none |
| `add_report` | `report` (community only) | writes DB |
| `smoke_test` | `id`, `duration_s` (5–3600), `stop_after` | **starts a game**, blocks while observing; with `stop_after` it sends SIGTERM afterwards |
| `verify_run` | `run_id`, `status`, `notes`, `anticheat?` | writes a `verified_test` report |
| `export_reports` / `import_reports` | `path` (absolute) | writes / reads a signed bundle |
| `report_key` | — | creates the signing key on first use |
| `analyze_driver` / `scan_drivers` | `path` / `dir` (absolute) | none (static PE parsing) |

## Clients
- Qt: `desktop/src/DaemonClient.{h,cpp}`
- Python (stdlib only): `sdk/python/kproton_client.py`
- Rust: the `kproton-ipc` crate (`Request`, `Envelope`, `decode_request`)

The protocol is not a stable public API before 1.0. Changes bump `v` and regenerate the schemas.
