# Research Notes (status as of writing; re-verify before relying on any item)

## Existing projects KProton builds on
- **Wine**: Win32/NT user-mode implementation. Since Wine 9/10 it can use the NTSYNC
  kernel driver (mainline Linux 6.14+) for NT sync objects. KProton reports `/dev/ntsync`.
- **Proton / GE-Proton**: Wine plus DXVK (D3D8–11 → Vulkan), VKD3D-Proton (D3D12 → Vulkan),
  and the Steam Linux Runtime ("sniper" container via pressure-vessel).
- **umu-launcher**: runs Proton outside Steam inside the Steam Runtime. It is the planned
  path for launching non-Steam games.
- **Lutris / Heroic / Bottles**: prior art for prefix and runtime management.
- **ProtonDB / areweanticheatyet.com**: community compatibility data. These are reference
  sources only; nothing from them may be imported as verified test results.

## Anti-cheat
- **Easy Anti-Cheat**: Epic ships an official Linux/Proton module. The developer has to
  enable it per title (EOS developer portal). Steam provides the "Proton EasyAntiCheat
  Runtime" tool. Without developer opt-in it does not work, and KProton must report
  "requires developer configuration".
- **BattlEye**: also has official Proton support that the developer enables per title,
  delivered through the "Proton BattlEye Runtime".
- **VAC**: works under Proton (Valve).
- **Riot Vanguard, RICOCHET, EA Javelin (kernel mode), FACEIT, and similar**: depend on a
  Windows kernel driver and Windows-specific attestation (Secure Boot/TPM state, kernel
  callbacks). No legitimate Linux path exists without vendor cooperation. A real Linux
  equivalent would need the vendor to ship a Linux-native component, for example:
  a signed kernel module, eBPF or LSM-based integrity monitoring, or IMA/TPM remote
  attestation. KProton can only document these requirements and offer integration hooks.
  Translating NT kernel APIs would **not** make those drivers trustworthy or acceptable to
  their vendors.

## Windows NT driver model (for Phase 4 analysis only)
- Kernel drivers are PE32+ images with `Subsystem = IMAGE_SUBSYSTEM_NATIVE (1)`. They
  import from `ntoskrnl.exe` and `HAL.dll`. KMDF drivers also bind `WDF01000.sys` through
  `WdfVersionBind`. Minifilters import `FLTMGR.SYS`.
- WDM drivers export `DriverEntry` and fill in `DRIVER_OBJECT.MajorFunction[]` IRP handlers.
- Windows 10+ requires Microsoft attestation or WHQL signatures (Authenticode in the
  security directory) on x64.
- KProton's analysis will be static only: headers, imports, sections, and whether a
  signature is present. It will never load or execute a driver on the host.
