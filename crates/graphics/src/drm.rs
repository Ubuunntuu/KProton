use serde::Serialize;
use std::{fs, path::Path};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Vendor { Nvidia, Amd, Intel, Other }

impl Vendor {
    pub fn from_pci(id: u16) -> Self { match id { 0x10de => Self::Nvidia, 0x1002 => Self::Amd, 0x8086 => Self::Intel, _ => Self::Other } }
}

#[derive(Debug, Clone, Serialize)]
pub struct Gpu {
    pub card: String,
    pub pci_slot: Option<String>,
    pub vendor: Vendor,
    pub vendor_id: u16,
    pub device_id: u16,
    pub kernel_driver: Option<String>,
    pub boot_vga: bool,
    /// amdgpu exposes these in sysfs; other drivers do not.
    pub vram_total_bytes: Option<u64>,
}

fn hex(p: &Path) -> Option<u16> { u16::from_str_radix(fs::read_to_string(p).ok()?.trim().trim_start_matches("0x"), 16).ok() }

/// Enumerate `/sys/class/drm/cardN` (not connector nodes like card1-DP-1).
pub fn enumerate_in(root: &Path) -> Vec<Gpu> {
    let Ok(rd) = fs::read_dir(root) else { return vec![] };
    let mut out: Vec<Gpu> = rd.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().into_owned();
        let n = name.strip_prefix("card")?;
        if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) { return None; }
        let dev = e.path().join("device");
        let vendor_id = hex(&dev.join("vendor"))?;
        Some(Gpu {
            card: name, vendor: Vendor::from_pci(vendor_id), vendor_id,
            device_id: hex(&dev.join("device")).unwrap_or(0),
            kernel_driver: fs::read_link(dev.join("driver")).ok().and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned())),
            pci_slot: fs::canonicalize(&dev).ok().and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned())),
            boot_vga: fs::read_to_string(dev.join("boot_vga")).is_ok_and(|s| s.trim() == "1"),
            vram_total_bytes: fs::read_to_string(dev.join("mem_info_vram_total")).ok().and_then(|s| s.trim().parse().ok()),
        })
    }).collect();
    out.sort_by(|a, b| a.card.cmp(&b.card));
    out
}

pub fn enumerate() -> Vec<Gpu> { enumerate_in(Path::new("/sys/class/drm")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fake_sysfs() {
        let d = tempfile::tempdir().unwrap();
        let dev = d.path().join("card0/device");
        fs::create_dir_all(&dev).unwrap();
        fs::write(dev.join("vendor"), "0x10de\n").unwrap();
        fs::write(dev.join("device"), "0x2484\n").unwrap();
        fs::write(dev.join("boot_vga"), "1\n").unwrap();
        fs::create_dir_all(d.path().join("card0-DP-1")).unwrap();
        let g = enumerate_in(d.path());
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].vendor, Vendor::Nvidia);
        assert_eq!(g[0].device_id, 0x2484);
        assert!(g[0].boot_vga);
    }
}
