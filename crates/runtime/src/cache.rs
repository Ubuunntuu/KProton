//! Shader cache inspection (read-only sizes; clearing is an explicit, separate action).
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct CacheDir { pub kind: &'static str, pub path: PathBuf, pub bytes: u64 }

/// Recursive size without following symlinks; bounded depth.
pub fn dir_size(p: &Path) -> u64 {
    fn walk(p: &Path, depth: u32) -> u64 {
        if depth > 16 { return 0; }
        let Ok(rd) = std::fs::read_dir(p) else { return 0 };
        rd.flatten().map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => walk(&e.path(), depth + 1),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        }).sum()
    }
    walk(p, 0)
}

/// Steam per-app shader cache (Fossilize + DXVK/VKD3D caches).
pub fn steam_app_cache(library: &Path, appid: u32) -> Option<CacheDir> {
    let p = library.join("steamapps/shadercache").join(appid.to_string());
    p.is_dir().then(|| CacheDir { kind: "steam_shadercache", bytes: dir_size(&p), path: p })
}

/// Driver-level caches in the user's cache dir.
pub fn driver_caches(home: &Path) -> Vec<CacheDir> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(".cache"));
    [("nvidia_glcache", "nvidia/GLCache"), ("mesa_shader_cache", "mesa_shader_cache"), ("mesa_shader_cache_db", "mesa_shader_cache_db")]
        .iter().filter_map(|(k, rel)| { let p = base.join(rel); p.is_dir().then(|| CacheDir { kind: k, bytes: dir_size(&p), path: p }) }).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes() {
        let d = tempfile::tempdir().unwrap();
        let c = d.path().join("steamapps/shadercache/730/fozpipelinesv6");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(c.join("a.foz"), vec![0u8; 1000]).unwrap();
        std::os::unix::fs::symlink("/usr", c.join("link")).unwrap();
        assert_eq!(super::steam_app_cache(d.path(), 730).unwrap().bytes, 1000);
        assert!(super::steam_app_cache(d.path(), 1).is_none());
    }
}
