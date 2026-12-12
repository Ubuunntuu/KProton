//! NT kernel API → Linux facility research map.
//!
//! This is a RESEARCH TABLE, not a translation layer. For each NT kernel API
//! family it records the closest Linux facility and how feasible a faithful,
//! safe equivalent is. Feasibility is a documented engineering judgement (see
//! documentation/kernel-research.md), not a test result.
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Feasibility {
    /// A user-mode reimplementation exists or is straightforward (Wine does much of this).
    UserModeEquivalent,
    /// A Linux analogue exists but semantics differ substantially.
    PartialAnalogue,
    /// Only meaningful inside a real kernel; would require running foreign code in ring 0.
    KernelOnly,
    /// Inspecting or controlling other processes / the kernel itself. Linux confines this
    /// deliberately (ptrace scope, LSMs, lockdown); emulating it is a security hole.
    PrivilegedIntrospection,
}

#[derive(Debug, Clone, Serialize)]
pub struct Family {
    pub id: &'static str,
    pub description: &'static str,
    pub linux_analogue: &'static str,
    pub feasibility: Feasibility,
}

macro_rules! fam { ($id:expr, $d:expr, $l:expr, $f:ident) => { Family { id: $id, description: $d, linux_analogue: $l, feasibility: Feasibility::$f } } }

pub const FAMILIES: &[Family] = &[
    fam!("rtl", "Runtime library (strings, bitmaps, lists)", "libc / kernel lib helpers", UserModeEquivalent),
    fam!("ex", "Executive: pools, lookaside lists, work items, fast mutexes", "kmalloc/slab, workqueues, mutex", UserModeEquivalent),
    fam!("ke_sync", "Kernel dispatcher objects: events, mutexes, semaphores, timers, waits", "futex / NTSYNC (/dev/ntsync), hrtimers", UserModeEquivalent),
    fam!("ke_irql", "IRQL, DPCs, spinlocks, APCs", "spinlocks, softirq/tasklets; no IRQL concept", KernelOnly),
    fam!("io", "I/O manager: IRPs, device objects, symbolic links", "VFS + char devices, ioctl; Wine winedevice hosts some in user mode", PartialAnalogue),
    fam!("ob", "Object manager: references, handles", "struct kref, file descriptors", PartialAnalogue),
    fam!("mm", "Memory manager: MDLs, mapping, physical memory", "get_user_pages, vmap, dma-buf", KernelOnly),
    fam!("ps", "Processes/threads: creation, lookup, info", "task_struct, kthreads; procfs", PartialAnalogue),
    fam!("zw", "Zw*/Nt* system services called from kernel mode", "VFS/syscall internals", PartialAnalogue),
    fam!("cm", "Configuration manager (registry)", "no kernel registry; Wine stores it in user mode", UserModeEquivalent),
    fam!("se", "Security reference monitor: tokens, access checks", "credentials, LSM hooks", PartialAnalogue),
    fam!("flt", "Filter manager (file-system minifilters)", "fanotify, LSM file hooks, eBPF", PartialAnalogue),
    fam!("wdf", "Kernel-Mode Driver Framework", "Linux driver model (no direct equivalent)", PartialAnalogue),
    fam!("hal", "Hardware abstraction layer: ports, timers, buses", "arch-specific kernel code", KernelOnly),
    fam!("wmi_etw", "WMI / ETW tracing", "tracepoints, ftrace, eBPF", PartialAnalogue),
    fam!("callbacks", "Process/thread/image/object/registry notification callbacks", "LSM hooks, eBPF tracing (privileged)", PrivilegedIntrospection),
    fam!("introspection", "Attaching to / reading other processes, system module enumeration", "ptrace / process_vm_readv / kallsyms — confined by Yama, lockdown", PrivilegedIntrospection),
    fam!("other", "Unclassified", "—", PartialAnalogue),
];

/// Specific APIs that inspect or control other processes or the kernel. These are
/// the primitives kernel anti-cheat relies on; they get their own family.
const CALLBACK_APIS: &[&str] = &[
    "PsSetCreateProcessNotifyRoutine", "PsSetCreateProcessNotifyRoutineEx", "PsSetCreateProcessNotifyRoutineEx2",
    "PsSetCreateThreadNotifyRoutine", "PsSetCreateThreadNotifyRoutineEx", "PsSetLoadImageNotifyRoutine", "PsSetLoadImageNotifyRoutineEx",
    "ObRegisterCallbacks", "CmRegisterCallback", "CmRegisterCallbackEx", "KeRegisterBugCheckCallback", "IoRegisterShutdownNotification",
];
const INTROSPECTION_APIS: &[&str] = &[
    "KeStackAttachProcess", "KeUnstackDetachProcess", "KeAttachProcess", "MmCopyVirtualMemory", "MmCopyMemory",
    "MmGetSystemRoutineAddress", "ZwQuerySystemInformation", "NtQuerySystemInformation", "PsLookupProcessByProcessId",
    "PsGetProcessPeb", "PsGetProcessWow64Process", "ObReferenceObjectByHandle", "ZwOpenProcess", "MmMapIoSpace", "MmGetPhysicalAddress",
];

pub fn classify(api: &str, dll: &str) -> &'static str {
    if CALLBACK_APIS.contains(&api) { return "callbacks"; }
    if INTROSPECTION_APIS.contains(&api) { return "introspection"; }
    if dll == "fltmgr.sys" { return "flt"; }
    if dll == "wdfldr.sys" { return "wdf"; }
    if dll == "hal.dll" { return "hal"; }
    let p = |x: &str| api.starts_with(x);
    if p("Rtl") || p("_") || p("str") || p("wcs") || p("mem") || p("sprintf") || p("swprintf") || p("_snwprintf") { "rtl" }
    else if p("Ex") || p("ExAllocate") { "ex" }
    else if p("KeAcquire") || p("KeRelease") || p("KeRaise") || p("KeLower") || p("KeGetCurrentIrql") || p("KfRaise") || p("KfLower")
        || p("KeInsertQueueDpc") || p("KeInitializeDpc") || p("KeInsertQueueApc") || p("KeInitializeApc") { "ke_irql" }
    else if p("Ke") || p("Kf") { "ke_sync" }
    else if p("Io") || p("Iof") { "io" }
    else if p("Ob") || p("Obf") { "ob" }
    else if p("Mm") { "mm" }
    else if p("Ps") { "ps" }
    else if p("Zw") || p("Nt") { "zw" }
    else if p("Cm") { "cm" }
    else if p("Se") { "se" }
    else if p("Wmi") || p("Etw") { "wmi_etw" }
    else { "other" }
}

#[derive(Debug, Clone, Serialize)]
pub struct FamilyUsage {
    pub family: &'static Family,
    pub apis: Vec<String>,
    /// How many of these APIs Wine's ntoskrnl.exe/hal.dll export. An export may be a
    /// stub; this is an upper bound on Wine's user-mode coverage, not proof of function.
    pub exported_by_wine: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportResearch {
    pub families: Vec<FamilyUsage>,
    pub kernel_import_total: usize,
    pub exported_by_wine_total: Option<usize>,
    pub privileged_introspection_apis: Vec<String>,
    pub worst_feasibility: Option<Feasibility>,
}

/// `wine_exports`: names exported by Wine's kernel-side PE builtins, if available.
pub fn research(imports: &BTreeMap<String, Vec<String>>, wine_exports: Option<&BTreeSet<String>>) -> ImportResearch {
    let mut by: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    for (dll, apis) in imports {
        if !(dll.ends_with(".sys") || dll == "ntoskrnl.exe" || dll == "hal.dll") { continue; }
        for a in apis { by.entry(classify(a, dll)).or_default().push(a.clone()); }
    }
    let families: Vec<FamilyUsage> = FAMILIES.iter().filter_map(|f| {
        let apis = by.remove(f.id)?;
        let exported_by_wine = wine_exports.map(|w| apis.iter().filter(|a| w.contains(*a)).count());
        Some(FamilyUsage { family: f, apis, exported_by_wine })
    }).collect();
    let total = families.iter().map(|f| f.apis.len()).sum();
    ImportResearch {
        kernel_import_total: total,
        exported_by_wine_total: wine_exports.map(|_| families.iter().filter_map(|f| f.exported_by_wine).sum()),
        privileged_introspection_apis: families.iter().filter(|f| f.family.feasibility == Feasibility::PrivilegedIntrospection).flat_map(|f| f.apis.clone()).collect(),
        worst_feasibility: families.iter().map(|f| f.family.feasibility).max(),
        families,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classification() {
        assert_eq!(classify("ObRegisterCallbacks", "ntoskrnl.exe"), "callbacks");
        assert_eq!(classify("MmCopyVirtualMemory", "ntoskrnl.exe"), "introspection");
        assert_eq!(classify("KeWaitForSingleObject", "ntoskrnl.exe"), "ke_sync");
        assert_eq!(classify("KeAcquireSpinLockRaiseToDpc", "ntoskrnl.exe"), "ke_irql");
        assert_eq!(classify("IofCompleteRequest", "ntoskrnl.exe"), "io");
        assert_eq!(classify("FltRegisterFilter", "fltmgr.sys"), "flt");
        assert_eq!(classify("RtlInitUnicodeString", "ntoskrnl.exe"), "rtl");
    }
    #[test]
    fn research_summary() {
        let mut imp = BTreeMap::new();
        imp.insert("ntoskrnl.exe".to_string(), vec!["IoCreateDevice".to_string(), "ObRegisterCallbacks".to_string(), "RtlInitUnicodeString".to_string()]);
        imp.insert("kernel32.dll".to_string(), vec!["CreateFileW".to_string()]);
        let wine: BTreeSet<String> = ["IoCreateDevice", "RtlInitUnicodeString"].iter().map(|s| s.to_string()).collect();
        let r = research(&imp, Some(&wine));
        assert_eq!(r.kernel_import_total, 3);
        assert_eq!(r.exported_by_wine_total, Some(2));
        assert_eq!(r.privileged_introspection_apis, vec!["ObRegisterCallbacks"]);
        assert_eq!(r.worst_feasibility, Some(Feasibility::PrivilegedIntrospection));
    }
}
