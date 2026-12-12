//! System Wine detection. Runs `wine --version` (a read-only query) for each
//! candidate binary found on PATH or in well-known locations.
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize)]
pub struct WineInstall { pub binary: PathBuf, pub version: String, pub variant: WineVariant }

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WineVariant { Stable, Development, Staging, Other }

/// Parses e.g. "wine-11.22 (Staging)" -> ("11.22", Staging).
pub fn parse_version(s: &str) -> Option<(String, WineVariant)> {
    let s = s.trim();
    let rest = s.strip_prefix("wine-")?;
    let ver = rest.split_whitespace().next()?.to_string();
    let variant = if rest.contains("Staging") { WineVariant::Staging } else {
        // Wine: even minor (x.0) = stable; odd/non-zero minor = development.
        match ver.split('.').nth(1).and_then(|m| m.split('-').next()?.parse::<u32>().ok()) {
            Some(0) => WineVariant::Stable, Some(_) => WineVariant::Development, None => WineVariant::Other,
        }
    };
    Some((ver, variant))
}

fn candidates() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).map(|d| d.join("wine")).collect()).unwrap_or_default();
    v.extend(["/opt/wine-stable/bin/wine", "/opt/wine-staging/bin/wine", "/opt/wine-devel/bin/wine"].map(PathBuf::from));
    v
}

pub fn probe(bin: &Path) -> Option<WineInstall> {
    let out = Command::new(bin).arg("--version").env("WINEDEBUG", "-all").output().ok()?;
    let (version, variant) = parse_version(&String::from_utf8_lossy(&out.stdout))?;
    Some(WineInstall { binary: bin.into(), version, variant })
}

pub fn detect() -> Vec<WineInstall> {
    let mut seen = std::collections::HashSet::new();
    candidates().into_iter().filter(|p| p.is_file())
        .filter(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())))
        .filter_map(|p| probe(&p)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert_eq!(parse_version("wine-11.22 (Staging)\n"), Some(("11.22".into(), WineVariant::Staging)));
        assert_eq!(parse_version("wine-10.0"), Some(("10.0".into(), WineVariant::Stable)));
        assert_eq!(parse_version("wine-10.5"), Some(("10.5".into(), WineVariant::Development)));
        assert_eq!(parse_version("nope"), None);
    }
}
