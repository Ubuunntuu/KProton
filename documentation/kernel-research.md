# Kernel Research Engine

## Scope and safety
- **Static analysis only.** KProton parses PE headers, sections, imports, exports and
  debug info with `goblin`. It never maps a driver for execution and never loads a Linux
  kernel module.
- **Hardened parsing.** Files over 128 MiB are refused, and the parser runs inside
  `catch_unwind`. A unit test feeds 2,000 random mutations of a real driver header
  through the parser without a single panic.
- **Experiments that execute anything are confined to VMs** (KVM/QEMU). KProton detects
  `/dev/kvm` and `qemu-system-x86_64`, but the VM experiment runner is **not built yet**.

## Measured findings on the dev machine (Nobara 44, Wine 11.22 Staging, GE-Proton11-14)
| Observation | Value |
|---|---|
| Wine kernel-side `.sys` builtins (wine-staging, x86_64) | 23, all PE32+ with subsystem NATIVE, and every one is detected as a Wine builtin |
| Same in GE-Proton11-14 | 24. `wdfldr.sys` is a **user-mode** image, Proton's KMDF loader shim |
| Wine `ntoskrnl.exe` | **user-mode** image (it runs inside `winedevice.exe`), 1,673 exports |
| Wine driver imports covered by Wine's own exports | 100% (enforced by the `wine_drivers` integration test) |

This confirms how Wine works today: it already hosts *some* Windows drivers **in user
mode**. `winedevice.exe` loads them on top of a user-space `ntoskrnl.exe`. This is the only
safe and realistic route for NT kernel interface compatibility. It works for drivers whose
job is protocol or device logic (HID, filter stacks, USB through libusb, and so on). It
cannot work for drivers that need real ring-0 privileges.

## NT → Linux family map
Each kernel import is put into a family, and each family gets a feasibility class:

| Class | Meaning | Example families |
|---|---|---|
| user_mode_equivalent | A user-mode reimplementation exists or is straightforward | Rtl, Ex pools, Ke dispatcher objects (via futex/NTSYNC), Cm registry |
| partial_analogue | A Linux facility exists, but its semantics differ | Io/IRP vs VFS+ioctl, Ob vs kref/fds, Se vs LSM, Flt vs fanotify |
| kernel_only | Only meaningful in a real kernel | IRQL/DPC/APC, Mm MDLs and physical memory, HAL |
| privileged_introspection | Watching or controlling other processes or the kernel | Ps*/Ob*/Cm* notification callbacks, KeStackAttachProcess, MmCopyVirtualMemory |

The **privileged introspection** family is exactly what kernel anti-cheat is built on.
Linux restricts these primitives on purpose: Yama, lockdown, LSMs and module signing.
Emulating them for an untrusted Windows binary would create a rootkit-shaped hole, and it
still wouldn't give vendors any trust guarantee. KProton therefore flags these APIs and
never emulates them. A legitimate path needs a vendor-built Linux component; see
[anticheat-bridge.md](anticheat-bridge.md).

The Wine-export count is an *upper bound* on user-mode coverage, because exported
functions may be stubs. Measuring which exports are stubs is a planned experiment.

## Linux capability report
KProton reads `/boot/config-$(uname -r)` or `/proc/config.gz`, the active LSMs, module
signature enforcement, Yama ptrace scope, and KVM/QEMU availability. The config options it
reports include NTSYNC, BPF_LSM, IMA, TPM, MODULE_SIG_FORCE, LOCKDOWN, Landlock and
FANOTIFY, each with the reason it matters.

## Next experiments (not implemented)
1. Stub detection: disassemble Wine `ntoskrnl.exe` exports to tell real implementations
   from `__wine_stub`. The Ghidra MCP integration could help here.
2. A VM harness: boot a disposable QEMU guest and load test drivers **inside the guest**
   to observe their behaviour.
3. Corpus statistics over driver samples the user supplies. KProton does not ship
   third-party drivers.
