# Security Policy

## Principles
- **Unprivileged by default.** `kprotond` and the UI run as the desktop user. Nothing in Phase 1 needs root.
- **No anti-cheat circumvention.** KProton never hides processes, spoofs the Windows kernel or
  hardware identity, patches integrity checks, or suppresses anti-cheat requirements. When a
  game's anti-cheat has no official Linux support, KProton reports it as unsupported.
- **No kernel tampering.** KProton never loads Windows drivers into Linux. It does not install
  kernel modules, change boot parameters, or turn off Secure Boot, lockdown, SELinux or
  AppArmor. Any privileged action added later will require explicit consent each time, and
  will go through polkit.
- **Read-only toward user data.** Steam and game files are only read. Writes go to KProton's
  own XDG directories.

## Current controls
- IPC socket at `$XDG_RUNTIME_DIR/kproton/kprotond.sock`. The directory is 0700 and the socket
  0600. The daemon checks the peer UID with SO_PEERCRED and never falls back to `/tmp`.
- IPC frames are capped at 1 MiB. Requests carry a version and use a closed set of methods,
  so unknown methods are rejected.
- The config parser rejects unknown keys and validates every value. Saves are atomic.
- The VDF parser limits nesting depth. Steam `installdir` values containing path traversal
  are rejected. Compat tools that declare an `install_path` outside their own directory are ignored.
- The systemd unit sets `NoNewPrivileges` and `RestrictAddressFamilies`.

- **Report bundles are ed25519-signed.** The per-user key is stored 0600 in a 0700
  directory, and KProton refuses to use a key file that other users can read. Imported
  reports are forced to "community" by a database trigger, so they can never appear as
  verified.
- **Smoke tests read only the user's own processes** (`/proc/<pid>/environ`, filtered by
  UID). They send only SIGTERM, and only when `--stop` is given.
- **The Control Center starts `kprotond` from its own install directory or `PATH`.** No
  privileges are involved.

## Planned
- Signature and hash checks for downloaded runtimes (GE-Proton publishes sha512sum files).
- bubblewrap/pressure-vessel sandboxing for game environments.
- Fuzzing the VDF and PE parsers.

## Reporting
Please report vulnerabilities through a private GitHub security advisory on this repository.
