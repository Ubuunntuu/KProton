use crate::vdf;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Candidate Steam roots for native, legacy-symlink and Flatpak installs.
pub fn candidate_roots(home: &Path) -> Vec<PathBuf> {
    [".local/share/Steam", ".steam/steam", ".steam/root", ".var/app/com.valvesoftware.Steam/.local/share/Steam"]
        .iter().map(|p| home.join(p)).collect()
}

/// Existing roots, de-duplicated by canonical path (~/.steam/steam is usually a symlink).
pub fn find_roots(home: &Path, extra: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    candidate_roots(home).into_iter().chain(extra.iter().cloned())
        .filter(|p| p.join("steamapps").is_dir())
        .filter_map(|p| std::fs::canonicalize(&p).ok())
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

pub fn library_folders(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf()];
    if let Ok(s) = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
        if let Some(lf) = vdf::parse(&s).ok().as_ref().and_then(|o| o.obj("libraryfolders")) {
            for (_, v) in lf.iter() {
                if let vdf::Value::Obj(o) = v {
                    if let Some(p) = o.str("path").map(PathBuf::from) {
                        if p.is_absolute() && !out.contains(&p) { out.push(p); }
                    }
                }
            }
        }
    }
    out
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SteamApp {
    pub appid: u32,
    pub name: String,
    pub install_dir: PathBuf,
    pub library: PathBuf,
    pub size_on_disk: Option<u64>,
    pub state_flags: Option<u32>,
    pub kind: AppKind,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AppKind { Game, CompatTool, Runtime, Redistributable }

fn classify(appid: u32, name: &str) -> AppKind {
    // Steam Linux Runtime and Steamworks redistributables are not games.
    match appid {
        228980 => AppKind::Redistributable,
        1070560 | 1391110 | 1628350 | 4183110 => AppKind::Runtime,
        _ if name.starts_with("Proton") => AppKind::CompatTool,
        _ if name.starts_with("Steam Linux Runtime") => AppKind::Runtime,
        _ => AppKind::Game,
    }
}

pub fn parse_manifest(s: &str, library: &Path) -> Option<SteamApp> {
    let st = vdf::parse(s).ok()?;
    let a = st.obj("AppState")?;
    let appid: u32 = a.str("appid")?.parse().ok()?;
    let name = a.str("name").unwrap_or("").to_string();
    let dir = a.str("installdir")?;
    // Reject path traversal in installdir.
    if dir.contains('/') || dir == ".." || dir.is_empty() { return None; }
    Some(SteamApp {
        kind: classify(appid, &name), appid, name,
        install_dir: library.join("steamapps/common").join(dir), library: library.into(),
        size_on_disk: a.str("SizeOnDisk").and_then(|s| s.parse().ok()),
        state_flags: a.str("StateFlags").and_then(|s| s.parse().ok()),
    })
}

pub fn installed_apps(library: &Path) -> Vec<SteamApp> {
    let Ok(rd) = std::fs::read_dir(library.join("steamapps")) else { return vec![] };
    let mut v: Vec<_> = rd.flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("appmanifest_"))
        .filter_map(|e| parse_manifest(&std::fs::read_to_string(e.path()).ok()?, library))
        .collect();
    v.sort_by_key(|a| a.appid);
    v
}

/// Per-app compat tool selections from config/config.vdf ("0" = global default).
pub fn compat_tool_mapping(root: &Path) -> Vec<(u32, String)> {
    let Ok(s) = std::fs::read_to_string(root.join("config/config.vdf")) else { return vec![] };
    let Ok(o) = vdf::parse(&s) else { return vec![] };
    let m = o.obj("InstallConfigStore").and_then(|o| o.obj("Software")).and_then(|o| o.obj("Valve"))
        .and_then(|o| o.obj("Steam")).and_then(|o| o.obj("CompatToolMapping"));
    m.map(|m| m.iter().filter_map(|(k, v)| match v {
        vdf::Value::Obj(o) => Some((k.parse().ok()?, o.str("name")?.to_string())),
        _ => None,
    }).filter(|(_, n)| !n.is_empty()).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest() {
        let s = "\"AppState\"\n{\n\"appid\" \"730\"\n\"name\" \"Counter-Strike 2\"\n\"StateFlags\" \"4\"\n\"installdir\" \"Counter-Strike Global Offensive\"\n\"SizeOnDisk\" \"10\"\n}";
        let a = parse_manifest(s, Path::new("/lib")).unwrap();
        assert_eq!(a.appid, 730);
        assert_eq!(a.kind, AppKind::Game);
        assert_eq!(a.install_dir, Path::new("/lib/steamapps/common/Counter-Strike Global Offensive"));
    }
    #[test]
    fn rejects_traversal() {
        assert!(parse_manifest("AppState { appid 1 installdir \"../../etc\" }", Path::new("/l")).is_none());
        assert!(parse_manifest("AppState { appid 1 installdir \"..\" }", Path::new("/l")).is_none());
    }
    #[test]
    fn libraries_and_mapping() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        std::fs::create_dir_all(r.join("steamapps")).unwrap();
        std::fs::create_dir_all(r.join("config")).unwrap();
        std::fs::write(r.join("steamapps/libraryfolders.vdf"), "libraryfolders { 0 { path \"/mnt/games\" } 1 { path \"relative\" } }").unwrap();
        std::fs::write(r.join("config/config.vdf"), "InstallConfigStore { Software { Valve { Steam { CompatToolMapping { 0 { name \"GE\" } 440 { name \"\" } } } } } }").unwrap();
        assert_eq!(library_folders(r), vec![r.to_path_buf(), PathBuf::from("/mnt/games")]);
        assert_eq!(compat_tool_mapping(r), vec![(0, "GE".into())]);
    }
}
