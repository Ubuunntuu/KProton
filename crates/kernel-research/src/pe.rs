//! PE32/PE32+ analysis with an emphasis on Windows kernel drivers.
use goblin::pe::PE;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Refuse files larger than this (real drivers are far smaller).
pub const MAX_FILE: u64 = 128 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum PeError {
    #[error("I/O: {0}")] Io(#[from] std::io::Error),
    #[error("file too large ({0} bytes)")] TooLarge(u64),
    #[error("not a valid PE file: {0}")] Parse(String),
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImageKind { KernelDriver, NativeApplication, UserMode, Efi, Other }

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DriverModel {
    /// Classic Windows Driver Model (direct ntoskrnl/HAL use).
    Wdm,
    /// Kernel-Mode Driver Framework (binds via WDFLDR.SYS).
    Kmdf,
    /// File-system minifilter (FLTMGR.SYS).
    Minifilter,
    Ndis,
    StorageMiniport,
    HidMinidriver,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Wine's own PE builtin (marker in the DOS stub).
    WineBuiltin,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Section { pub name: String, pub virtual_size: u32, pub raw_size: u32, pub executable: bool, pub writable: bool }

#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    pub file_size: u64,
    pub machine: String,
    pub is_64: bool,
    pub subsystem: u16,
    pub subsystem_name: &'static str,
    pub kind: ImageKind,
    pub driver_models: Vec<DriverModel>,
    pub origin: Origin,
    pub timestamp: u32,
    pub image_base: u64,
    pub entry_rva: u64,
    pub size_of_image: u32,
    pub checksum: u32,
    /// DllCharacteristics flags of interest.
    pub force_integrity: bool,
    pub nx_compat: bool,
    pub dynamic_base: bool,
    pub high_entropy_va: bool,
    pub guard_cf: bool,
    /// Security directory present (an Authenticode blob is embedded). NOT verified.
    pub has_embedded_signature: bool,
    pub pdb_path: Option<String>,
    pub sections: Vec<Section>,
    /// Sections both writable and executable (unusual; flagged for review).
    pub wx_sections: Vec<String>,
    /// Imports grouped by lower-cased DLL name.
    pub imports: BTreeMap<String, Vec<String>>,
    pub import_count: usize,
    pub exports: Vec<String>,
}

fn subsystem_name(s: u16) -> &'static str {
    match s {
        1 => "native", 2 => "windows_gui", 3 => "windows_cui", 9 => "windows_ce_gui",
        10 => "efi_application", 11 => "efi_boot_service_driver", 12 => "efi_runtime_driver", 13 => "efi_rom",
        16 => "windows_boot_application", _ => "unknown",
    }
}

fn machine_name(m: u16) -> String {
    match m { 0x14c => "i386".into(), 0x8664 => "amd64".into(), 0xaa64 => "arm64".into(), 0x1c4 => "armnt".into(), o => format!("0x{o:04x}") }
}

const KERNEL_DLLS: &[&str] = &["ntoskrnl.exe", "hal.dll", "ntkrnlpa.exe", "ntkrnlmp.exe"];

pub fn analyze_bytes(bytes: &[u8], file_name: Option<&str>) -> Result<Analysis, PeError> {
    // goblin returns errors for malformed input; catch_unwind guards against any
    // panic on adversarial files so the daemon cannot be taken down by one.
    let pe = std::panic::catch_unwind(|| PE::parse(bytes))
        .map_err(|_| PeError::Parse("parser panicked".into()))?
        .map_err(|e| PeError::Parse(e.to_string()))?;
    let oh = pe.header.optional_header.ok_or_else(|| PeError::Parse("no optional header".into()))?;
    let wf = oh.windows_fields;
    let dc = wf.dll_characteristics;

    let mut imports: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for i in &pe.imports {
        let name = if i.name.starts_with("ORDINAL") { format!("#{}", i.ordinal) } else { i.name.to_string() };
        imports.entry(i.dll.to_ascii_lowercase()).or_default().push(name);
    }
    for v in imports.values_mut() { v.sort(); v.dedup(); }
    let import_count = imports.values().map(Vec::len).sum();
    let has = |d: &str| imports.contains_key(d);

    let is_sys = file_name.is_some_and(|n| n.to_ascii_lowercase().ends_with(".sys"));
    let kind = match wf.subsystem {
        1 if KERNEL_DLLS.iter().any(|d| has(d)) || is_sys => ImageKind::KernelDriver,
        1 => ImageKind::NativeApplication,
        2 | 3 | 9 => ImageKind::UserMode,
        10..=13 => ImageKind::Efi,
        _ => ImageKind::Other,
    };
    let mut models = vec![];
    if kind == ImageKind::KernelDriver {
        // Every non-KMDF kernel driver is WDM-based; framework/port models stack on top.
        models.push(if has("wdfldr.sys") { DriverModel::Kmdf } else { DriverModel::Wdm });
        if has("fltmgr.sys") { models.push(DriverModel::Minifilter); }
        if has("ndis.sys") { models.push(DriverModel::Ndis); }
        if has("storport.sys") || has("scsiport.sys") { models.push(DriverModel::StorageMiniport); }
        if has("hidclass.sys") { models.push(DriverModel::HidMinidriver); }
    }

    let sections: Vec<Section> = pe.sections.iter().map(|s| Section {
        name: String::from_utf8_lossy(&s.name).trim_end_matches('\0').to_string(),
        virtual_size: s.virtual_size, raw_size: s.size_of_raw_data,
        executable: s.characteristics & 0x2000_0000 != 0, writable: s.characteristics & 0x8000_0000 != 0,
    }).collect();
    let wx_sections = sections.iter().filter(|s| s.executable && s.writable).map(|s| s.name.clone()).collect();

    let sec_dir = oh.data_directories.get_certificate_table();
    let origin = if bytes.len() > 0x60 && bytes[0x40..0x60].windows(12).any(|w| w == b"Wine builtin" || w == b"Wine placehol") { Origin::WineBuiltin } else { Origin::Unknown };

    Ok(Analysis {
        file_size: bytes.len() as u64,
        machine: machine_name(pe.header.coff_header.machine), is_64: pe.is_64,
        subsystem: wf.subsystem, subsystem_name: subsystem_name(wf.subsystem), kind, driver_models: models, origin,
        timestamp: pe.header.coff_header.time_date_stamp, image_base: wf.image_base, entry_rva: pe.entry as u64,
        size_of_image: wf.size_of_image, checksum: wf.check_sum,
        force_integrity: dc & 0x0080 != 0, nx_compat: dc & 0x0100 != 0, dynamic_base: dc & 0x0040 != 0,
        high_entropy_va: dc & 0x0020 != 0, guard_cf: dc & 0x4000 != 0,
        has_embedded_signature: sec_dir.is_some_and(|d| d.size > 0 && d.virtual_address > 0),
        pdb_path: pe.debug_data.as_ref().and_then(|d| d.codeview_pdb70_debug_info.as_ref())
            .map(|c| String::from_utf8_lossy(c.filename).trim_end_matches('\0').to_string()),
        sections, wx_sections, imports, import_count,
        exports: pe.exports.iter().filter_map(|e| e.name.map(String::from)).take(4096).collect(),
    })
}

pub fn analyze_file(path: &Path) -> Result<Analysis, PeError> {
    let md = std::fs::metadata(path)?;
    if md.len() > MAX_FILE { return Err(PeError::TooLarge(md.len())); }
    let bytes = std::fs::read(path)?;
    analyze_bytes(&bytes, path.file_name().and_then(|n| n.to_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_garbage_and_truncation() {
        assert!(analyze_bytes(b"not a pe", None).is_err());
        let mut mz = vec![0u8; 0x100]; mz[0] = b'M'; mz[1] = b'Z'; mz[0x3c] = 0x80;
        assert!(analyze_bytes(&mz, None).is_err());
    }

    /// Fuzz-ish: random mutations of a valid header must never panic.
    #[test]
    fn mutations_never_panic() {
        let Some(p) = crate::scan::find_wine_driver_dirs().into_iter().next().and_then(|d| std::fs::read_dir(d).ok()?.flatten().find(|e| e.path().extension().is_some_and(|x| x == "sys")).map(|e| e.path())) else { return };
        let orig = std::fs::read(p).unwrap();
        let mut seed: u64 = 0x9e3779b97f4a7c15;
        for _ in 0..2000 {
            let mut b = orig.clone();
            for _ in 0..8 {
                seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                let i = (seed as usize) % b.len().min(4096);
                b[i] = (seed >> 32) as u8;
            }
            let _ = analyze_bytes(&b, Some("x.sys"));
        }
    }
}
