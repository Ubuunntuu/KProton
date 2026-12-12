//! Linux kernel capabilities relevant to compatibility research and to any
//! future vendor-provided Linux anti-cheat components. Read-only.
use serde::Serialize;
use std::collections::BTreeMap;
use std::io::Read;

/// Config options we report, with why they matter.
pub const OPTIONS: &[(&str, &str)] = &[
    ("CONFIG_NTSYNC", "NT synchronization primitives driver used by Wine"),
    ("CONFIG_FUTEX", "futexes (fsync / futex_waitv)"),
    ("CONFIG_USER_NS", "user namespaces (pressure-vessel / bubblewrap sandboxing)"),
    ("CONFIG_SECURITY_LANDLOCK", "unprivileged sandboxing"),
    ("CONFIG_BPF_LSM", "eBPF LSM programs (possible basis for vendor integrity monitors)"),
    ("CONFIG_BPF_SYSCALL", "eBPF"),
    ("CONFIG_IMA", "Integrity Measurement Architecture (remote attestation)"),
    ("CONFIG_TCG_TPM", "TPM support (attestation)"),
    ("CONFIG_MODULE_SIG", "kernel module signature support"),
    ("CONFIG_MODULE_SIG_FORCE", "reject unsigned modules"),
    ("CONFIG_SECURITY_LOCKDOWN_LSM", "kernel lockdown"),
    ("CONFIG_SECURITY_YAMA", "ptrace scope restrictions"),
    ("CONFIG_KVM", "virtualisation for isolated experiments"),
    ("CONFIG_FANOTIFY", "file access notification (minifilter analogue)"),
];

pub fn parse_config(s: &str) -> BTreeMap<String, String> {
    s.lines().filter_map(|l| {
        let l = l.trim();
        if let Some(rest) = l.strip_prefix("# ").and_then(|r| r.strip_suffix(" is not set")) { return Some((rest.to_string(), "n".to_string())); }
        let (k, v) = l.split_once('=')?;
        k.starts_with("CONFIG_").then(|| (k.to_string(), v.trim_matches('"').to_string()))
    }).collect()
}

fn read_config(release: &str) -> Option<(String, String)> {
    let boot = format!("/boot/config-{release}");
    if let Ok(s) = std::fs::read_to_string(&boot) { return Some((boot, s)); }
    let f = std::fs::File::open("/proc/config.gz").ok()?;
    let mut s = String::new();
    flate2::read::GzDecoder::new(f).take(16 << 20).read_to_string(&mut s).ok()?;
    Some(("/proc/config.gz".into(), s))
}

#[derive(Debug, Clone, Serialize)]
pub struct ConfigOption { pub name: &'static str, pub value: Option<String>, pub purpose: &'static str }

#[derive(Debug, Clone, Serialize)]
pub struct KernelCapabilities {
    pub release: String,
    pub config_source: Option<String>,
    pub options: Vec<ConfigOption>,
    pub active_lsms: Vec<String>,
    pub module_sig_enforce: Option<bool>,
    pub yama_ptrace_scope: Option<u8>,
    pub kvm_available: bool,
    pub qemu_available: bool,
}

pub fn detect() -> KernelCapabilities {
    let release = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_string();
    let cfg = read_config(&release);
    let map = cfg.as_ref().map(|(_, s)| parse_config(s)).unwrap_or_default();
    let in_path = |b: &str| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(b).is_file()));
    KernelCapabilities {
        config_source: cfg.map(|(p, _)| p),
        options: OPTIONS.iter().map(|(n, p)| ConfigOption { name: n, value: map.get(*n).cloned(), purpose: p }).collect(),
        active_lsms: std::fs::read_to_string("/sys/kernel/security/lsm").map(|s| s.trim().split(',').map(String::from).collect()).unwrap_or_default(),
        module_sig_enforce: std::fs::read_to_string("/sys/module/module/parameters/sig_enforce").ok().map(|s| s.trim() == "Y"),
        yama_ptrace_scope: std::fs::read_to_string("/proc/sys/kernel/yama/ptrace_scope").ok().and_then(|s| s.trim().parse().ok()),
        kvm_available: std::fs::OpenOptions::new().read(true).write(true).open("/dev/kvm").is_ok(),
        qemu_available: in_path("qemu-system-x86_64"),
        release,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn config_parse() {
        let m = super::parse_config("CONFIG_NTSYNC=m\n# CONFIG_MODULE_SIG_FORCE is not set\nCONFIG_LSM=\"lockdown,yama\"\n# comment\n");
        assert_eq!(m["CONFIG_NTSYNC"], "m");
        assert_eq!(m["CONFIG_MODULE_SIG_FORCE"], "n");
        assert_eq!(m["CONFIG_LSM"], "lockdown,yama");
    }
}
