# Architecture

```
 Qt/QML Control Center ──┐                    ┌── kproton CLI (falls back to in-process)
                         ▼                    ▼
        $XDG_RUNTIME_DIR/kproton/kprotond.sock  (JSON lines, v=1, uid-checked)
                         │
                     kprotond (tokio, current-thread, unprivileged)
                         │  spawn_blocking
                  kproton-ipc::handlers
     ┌─────────────┬─────────────┬──────────────┐
  system        graphics       runtime        core
 (procfs/sysfs) (DRM/NVML/ICD) (VDF/Steam/    (config/logging/paths)
                               Proton/Wine)
```

## Decisions
1. **Rust core with a Qt front end over IPC, not FFI bindings.** The UI then stays a thin
   client and can be replaced. The daemon can also serve the CLI or a future Steam Deck
   UI. No cxx-qt build complexity is needed.
2. **The daemon is per-user, not system-wide.** Nothing in this scope needs root. Future
   privileged actions will go through polkit-mediated helpers.
3. **No polling.** Live metrics are sampled only on request. The UI polls only while the
   performance page is visible.
4. **Parsers are pure functions over `&str`**, with I/O kept in thin wrappers. This makes
   them testable with fixtures and fuzzable.
5. **Reuse first.** We use Wine, Proton, DXVK, VKD3D-Proton and umu-launcher rather than
   forking them. NVML is reached through `nvml-wrapper`, which dlopens the library, so
   AMD/Intel systems need no NVIDIA libraries.
6. **The VDF parser is our own** (about 150 lines, bounded depth). Existing crates either
   didn't handle comments and conditionals the way we needed or pulled in large dependencies.
   This choice can be revisited.
