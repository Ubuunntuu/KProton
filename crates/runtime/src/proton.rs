use crate::vdf;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ProtonSource { SteamOfficial, CompatToolsD, UserConfigured }

#[derive(Debug, Clone, Serialize)]
pub struct ProtonBuild {
    /// Internal name Steam uses in CompatToolMapping.
    pub internal_name: String,
    pub display_name: String,
    pub path: PathBuf,
    pub version: Option<String>,
    pub source: ProtonSource,
    pub is_ge: bool,
    pub has_dxvk: bool,
    pub has_vkd3d_proton: bool,
}

/// `version` file: "<timestamp> <name>".
pub fn parse_version_file(s: &str) -> Option<String> { s.split_whitespace().nth(1).map(String::from) }

fn inspect(dir: &Path, internal: String, display: String, source: ProtonSource) -> Option<ProtonBuild> {
    if !dir.join("proton").is_file() { return None; }
    let version = std::fs::read_to_string(dir.join("version")).ok().and_then(|s| parse_version_file(&s));
    let files = ["files", "dist"].iter().map(|f| dir.join(f)).find(|p| p.is_dir());
    let has = |rel: &str| files.as_ref().is_some_and(|f| f.join(rel).exists());
    let is_ge = display.contains("GE") || version.as_deref().is_some_and(|v| v.starts_with("GE-"));
    Some(ProtonBuild {
        has_dxvk: has("lib/wine/dxvk") || has("lib64/wine/dxvk"),
        has_vkd3d_proton: has("lib/wine/vkd3d-proton") || has("lib64/wine/vkd3d-proton"),
        internal_name: internal, display_name: display, path: dir.into(), version, source, is_ge,
    })
}

/// Tools under `compatibilitytools.d`, using each `compatibilitytool.vdf`.
pub fn compat_tools_d(dir: &Path, source: ProtonSource) -> Vec<ProtonBuild> {
    let Ok(rd) = std::fs::read_dir(dir) else { return vec![] };
    rd.flatten().filter(|e| e.path().is_dir()).flat_map(|e| {
        let p = e.path();
        let manifest = std::fs::read_to_string(p.join("compatibilitytool.vdf")).ok().and_then(|s| vdf::parse(&s).ok());
        let tools = manifest.as_ref().and_then(|m| m.obj("compatibilitytools")).and_then(|m| m.obj("compat_tools"));
        let mut out = vec![];
        if let Some(t) = tools {
            for (name, v) in t.iter() {
                let vdf::Value::Obj(o) = v else { continue };
                let ip = o.str("install_path").unwrap_or(".");
                // Only accept install paths inside this tool directory.
                if ip != "." { continue; }
                let disp = o.str("display_name").unwrap_or(name).to_string();
                out.extend(inspect(&p, name.to_string(), disp, source.clone()));
            }
        } else {
            let n = e.file_name().to_string_lossy().into_owned();
            out.extend(inspect(&p, n.clone(), n, source.clone()));
        }
        out
    }).collect()
}

/// Official Valve Proton builds installed as Steam apps in `steamapps/common/Proton*`.
pub fn official(library: &Path) -> Vec<ProtonBuild> {
    let Ok(rd) = std::fs::read_dir(library.join("steamapps/common")) else { return vec![] };
    rd.flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        if !n.starts_with("Proton") { return None; }
        // Steam's internal name for official Proton: "proton_<major><minor>", but
        // that requires the app manifest mapping; we report display name only.
        inspect(&e.path(), n.clone(), n, ProtonSource::SteamOfficial)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ge_layout() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("GE");
        std::fs::create_dir_all(t.join("files/lib/wine/dxvk")).unwrap();
        std::fs::write(t.join("proton"), "#!/usr/bin/env python3").unwrap();
        std::fs::write(t.join("version"), "1795427215 GE-Proton11-14\n").unwrap();
        std::fs::write(t.join("compatibilitytool.vdf"), "compatibilitytools { compat_tools { \"GE-Proton11-14\" { install_path \".\" display_name \"GE-Proton11-14\" } \"evil\" { install_path \"/usr\" } } }").unwrap();
        // directory without a `proton` script is ignored
        std::fs::create_dir_all(d.path().join("junk")).unwrap();
        let v = compat_tools_d(d.path(), ProtonSource::CompatToolsD);
        assert_eq!(v.len(), 1);
        assert!(v[0].is_ge && v[0].has_dxvk && !v[0].has_vkd3d_proton);
        assert_eq!(v[0].version.as_deref(), Some("GE-Proton11-14"));
    }
}
