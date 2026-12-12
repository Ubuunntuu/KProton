//! Kernel version and the security posture relevant to KProton. We only
//! *report* these; KProton never changes them.
use serde::Serialize;
use std::fs;

#[derive(Debug, Clone, Serialize, Default)]
pub struct KernelInfo {
    pub release: String,
    pub version: Option<(u32, u32, u32)>,
    /// From /sys/kernel/security/lockdown, e.g. "integrity". None if unreadable.
    pub lockdown: Option<String>,
    /// Secure Boot state from EFI vars; None if not EFI / not readable.
    pub secure_boot: Option<bool>,
    pub tainted: Option<u64>,
    /// Kernel features relevant to Wine/Proton performance & sandboxing.
    pub features: KernelFeatures,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct KernelFeatures {
    /// NTSYNC driver (Linux 6.14+) used by Wine for NT sync primitives.
    pub ntsync: bool,
    /// futex_waitv (5.16+), used by fsync in Proton.
    pub futex_waitv: bool,
    /// Unprivileged user namespaces (needed by pressure-vessel / bwrap sandboxing).
    pub unprivileged_userns: Option<bool>,
    pub landlock: bool,
}

pub fn parse_release(s: &str) -> Option<(u32, u32, u32)> {
    let core = s.trim().split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next().flatten().unwrap_or(0)))
}

/// Lockdown file looks like "none [integrity] confidentiality".
pub fn parse_lockdown(s: &str) -> Option<String> {
    let a = s.find('[')?; let b = s[a..].find(']')? + a;
    Some(s[a + 1..b].to_string())
}

/// EFI var payload: 4 bytes attributes + 1 byte value.
pub fn parse_secure_boot(bytes: &[u8]) -> Option<bool> { bytes.get(4).map(|b| *b == 1) }

pub fn detect() -> KernelInfo {
    let release = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim().to_string();
    let version = parse_release(&release);
    let sb = fs::read_dir("/sys/firmware/efi/efivars").ok().and_then(|rd| {
        rd.flatten().find(|e| e.file_name().to_string_lossy().starts_with("SecureBoot-"))
            .and_then(|e| fs::read(e.path()).ok()).and_then(|b| parse_secure_boot(&b))
    });
    let userns = fs::read_to_string("/proc/sys/kernel/unprivileged_userns_clone").ok()
        .map(|s| s.trim() == "1")
        .or_else(|| fs::read_to_string("/proc/sys/user/max_user_namespaces").ok().map(|s| s.trim() != "0"));
    KernelInfo {
        lockdown: fs::read_to_string("/sys/kernel/security/lockdown").ok().and_then(|s| parse_lockdown(&s)),
        secure_boot: sb,
        tainted: fs::read_to_string("/proc/sys/kernel/tainted").ok().and_then(|s| s.trim().parse().ok()),
        features: KernelFeatures {
            ntsync: std::path::Path::new("/dev/ntsync").exists(),
            futex_waitv: version.is_some_and(|v| (v.0, v.1) >= (5, 16)),
            unprivileged_userns: userns,
            landlock: fs::read_to_string("/sys/kernel/security/lsm").is_ok_and(|s| s.split(',').any(|l| l == "landlock")),
        },
        release, version,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release() {
        assert_eq!(parse_release("7.3.4-202.nobara.fc44.x86_64"), Some((7, 3, 4)));
        assert_eq!(parse_release("6.8.0-rc1"), Some((6, 8, 0)));
        assert_eq!(parse_release("6.1"), Some((6, 1, 0)));
        assert_eq!(parse_release("garbage"), None);
    }
    #[test]
    fn lockdown() { assert_eq!(parse_lockdown("none [integrity] confidentiality\n").as_deref(), Some("integrity")); }
    #[test]
    fn secure_boot() {
        assert_eq!(parse_secure_boot(&[6, 0, 0, 0, 1]), Some(true));
        assert_eq!(parse_secure_boot(&[6, 0, 0, 0, 0]), Some(false));
        assert_eq!(parse_secure_boot(&[6]), None);
    }
}
