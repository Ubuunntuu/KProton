use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct IcdManifest { pub file: PathBuf, pub library_path: String, pub api_version: Option<String> }

#[derive(Deserialize)]
struct Raw { #[serde(rename = "ICD")] icd: RawIcd }
#[derive(Deserialize)]
struct RawIcd { library_path: String, api_version: Option<String> }

pub fn parse_manifest(file: &Path, s: &str) -> Option<IcdManifest> {
    let r: Raw = serde_json::from_str(s).ok()?;
    Some(IcdManifest { file: file.into(), library_path: r.icd.library_path, api_version: r.icd.api_version })
}

/// Loader search order (subset): XDG config/data dirs, /etc, /usr/share.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("/etc/vulkan/icd.d"), PathBuf::from("/usr/local/share/vulkan/icd.d"), PathBuf::from("/usr/share/vulkan/icd.d")];
    if let Some(h) = std::env::var_os("HOME") { v.insert(0, PathBuf::from(h).join(".local/share/vulkan/icd.d")); }
    v
}

pub fn installed_icds() -> Vec<IcdManifest> {
    search_dirs().iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| parse_manifest(&e.path(), &std::fs::read_to_string(e.path()).ok()?))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn nvidia_manifest() {
        let m = super::parse_manifest("x.json".as_ref(), r#"{"file_format_version":"1.0.1","ICD":{"library_path":"libGLX_nvidia.so.0","api_version":"1.4.357"}}"#).unwrap();
        assert_eq!(m.api_version.as_deref(), Some("1.4.357"));
        assert!(super::parse_manifest("x".as_ref(), "{}").is_none());
    }
}
