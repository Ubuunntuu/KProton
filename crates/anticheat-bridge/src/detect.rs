//! File-signature anti-cheat detection.
//!
//! Signatures are publicly known file/directory names that these products ship
//! with games. A match is *evidence of presence*, not of support. Products whose
//! components are installed system-wide rather than in the game directory
//! (e.g. RICOCHET, which ships inside the game's own binaries) cannot be
//! reliably detected this way and are only known through database entries.
use crate::AntiCheat;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy)]
enum Kind { Dir, File }

struct Sig { ac: AntiCheat, kind: Kind, name: &'static str }

const SIGS: &[Sig] = &[
    Sig { ac: AntiCheat::EasyAntiCheat, kind: Kind::Dir, name: "easyanticheat" },
    Sig { ac: AntiCheat::EasyAntiCheat, kind: Kind::File, name: "start_protected_game.exe" },
    Sig { ac: AntiCheat::EasyAntiCheat, kind: Kind::File, name: "easyanticheat_eos_setup.exe" },
    Sig { ac: AntiCheat::EasyAntiCheat, kind: Kind::File, name: "easyanticheat_setup.exe" },
    Sig { ac: AntiCheat::BattlEye, kind: Kind::Dir, name: "battleye" },
    Sig { ac: AntiCheat::BattlEye, kind: Kind::File, name: "beservice.exe" },
    Sig { ac: AntiCheat::BattlEye, kind: Kind::File, name: "beservice_x64.exe" },
    Sig { ac: AntiCheat::BattlEye, kind: Kind::File, name: "beclient_x64.dll" },
    Sig { ac: AntiCheat::RiotVanguard, kind: Kind::File, name: "vgk.sys" },
    Sig { ac: AntiCheat::RiotVanguard, kind: Kind::File, name: "vgc.exe" },
    Sig { ac: AntiCheat::EaJavelin, kind: Kind::File, name: "eaanticheat.gameservicelauncher.exe" },
    Sig { ac: AntiCheat::EaJavelin, kind: Kind::File, name: "eaanticheat.installer.exe" },
    Sig { ac: AntiCheat::NprotectGameGuard, kind: Kind::Dir, name: "gameguard" },
    Sig { ac: AntiCheat::NprotectGameGuard, kind: Kind::File, name: "gamemon.des" },
    Sig { ac: AntiCheat::Xigncode3, kind: Kind::File, name: "x3.xem" },
];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Detection {
    pub anticheat: AntiCheat,
    pub name: &'static str,
    /// Matched paths (capped).
    pub evidence: Vec<PathBuf>,
    /// Linux shared objects found inside the anti-cheat's own directory, e.g.
    /// `easyanticheat_x64.so`. Presence suggests Linux support was shipped, but the
    /// developer must also have enabled it server-side; this alone proves nothing.
    pub linux_modules: Vec<PathBuf>,
    /// EAC Settings.json product id, where available.
    pub product_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ScanReport {
    pub detections: Vec<Detection>,
    pub entries_scanned: usize,
    /// True if the scan stopped at the entry/depth limit (results may be incomplete).
    pub truncated: bool,
}

pub const MAX_DEPTH: usize = 8;
pub const MAX_ENTRIES: usize = 200_000;
const MAX_EVIDENCE: usize = 8;

pub fn scan(root: &Path) -> ScanReport {
    let mut rep = ScanReport::default();
    let mut found: Vec<Detection> = vec![];
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            rep.entries_scanned += 1;
            if rep.entries_scanned > MAX_ENTRIES { rep.truncated = true; break; }
            // file_type() does not follow symlinks: never traverse out of the game dir.
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            let path = e.path();
            for s in SIGS {
                let hit = match s.kind { Kind::Dir => ft.is_dir(), Kind::File => ft.is_file() } && name == s.name;
                if !hit { continue; }
                let d = match found.iter_mut().find(|d| d.anticheat == s.ac) {
                    Some(d) => d,
                    None => { found.push(Detection { anticheat: s.ac, name: s.ac.display(), evidence: vec![], linux_modules: vec![], product_id: None }); found.last_mut().unwrap() }
                };
                if d.evidence.len() < MAX_EVIDENCE { d.evidence.push(path.clone()); }
                if matches!(s.kind, Kind::Dir) { inspect_ac_dir(&path, d); }
            }
            if ft.is_dir() {
                if depth + 1 < MAX_DEPTH { stack.push((path, depth + 1)); } else { rep.truncated = true; }
            }
        }
        if rep.truncated && rep.entries_scanned > MAX_ENTRIES { break; }
    }
    found.sort_by_key(|d| d.anticheat);
    rep.detections = found;
    rep
}

fn inspect_ac_dir(dir: &Path, d: &mut Detection) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        if e.file_type().is_ok_and(|t| t.is_file()) && n.ends_with(".so") && d.linux_modules.len() < MAX_EVIDENCE {
            d.linux_modules.push(e.path());
        }
        if n == "settings.json" && d.anticheat == AntiCheat::EasyAntiCheat {
            // Bounded read: settings files are tiny.
            if let Ok(s) = std::fs::read_to_string(e.path())
                && s.len() < 64 * 1024 {
                    d.product_id = serde_json::from_str::<serde_json::Value>(&s).ok()
                        .and_then(|v| v.get("productid").and_then(|p| p.as_str()).map(String::from));
                }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn detects_eac_with_linux_module() {
        let d = tempfile::tempdir().unwrap();
        let eac = d.path().join("Game/EasyAntiCheat");
        fs::create_dir_all(&eac).unwrap();
        fs::write(eac.join("easyanticheat_x64.so"), "").unwrap();
        fs::write(eac.join("Settings.json"), r#"{"productid":"abc123","title":"X"}"#).unwrap();
        fs::write(d.path().join("start_protected_game.exe"), "").unwrap();
        let r = scan(d.path());
        assert_eq!(r.detections.len(), 1);
        let x = &r.detections[0];
        assert_eq!(x.anticheat, AntiCheat::EasyAntiCheat);
        assert_eq!(x.evidence.len(), 2);
        assert_eq!(x.linux_modules.len(), 1);
        assert_eq!(x.product_id.as_deref(), Some("abc123"));
    }
    #[test]
    fn multiple_and_none() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("BattlEye")).unwrap();
        fs::write(d.path().join("bin/x").with_file_name("vgc.exe"), "").ok();
        fs::create_dir_all(d.path().join("bin")).unwrap();
        fs::write(d.path().join("bin/vgc.exe"), "").unwrap();
        let r = scan(d.path());
        let acs: Vec<_> = r.detections.iter().map(|d| d.anticheat).collect();
        assert_eq!(acs, vec![AntiCheat::BattlEye, AntiCheat::RiotVanguard]);
        let empty = tempfile::tempdir().unwrap();
        assert!(scan(empty.path()).detections.is_empty());
    }
    #[test]
    fn does_not_follow_symlinks_and_respects_depth() {
        let d = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::create_dir_all(outside.path().join("BattlEye")).unwrap();
        std::os::unix::fs::symlink(outside.path(), d.path().join("link")).unwrap();
        let deep = d.path().join("a/b/c/d/e/f/g/h/i");
        fs::create_dir_all(deep.join("BattlEye")).unwrap();
        let r = scan(d.path());
        assert!(r.detections.is_empty());
        assert!(r.truncated);
    }
}
