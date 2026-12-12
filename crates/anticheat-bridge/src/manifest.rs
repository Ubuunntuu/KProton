//! Developer integration manifest: `kproton-anticheat.toml` in the game's install
//! directory. A game developer (or anti-cheat vendor) ships this file to declare,
//! in a machine-readable way, how the game supports Linux. See
//! documentation/anticheat-bridge.md for the specification.
//!
//! The manifest is *a declaration by the developer*, recorded as such. It can
//! raise a game from "unknown" to the declared status with source "developer";
//! it is never treated as a verified test.
use crate::{AntiCheat, SupportStatus};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE_NAME: &str = "kproton-anticheat.toml";
pub const SPEC_VERSION: u32 = 1;

/// KProton Anti-Cheat Bridge developer manifest (`kproton-anticheat.toml`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub spec_version: u32,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub anticheat: AntiCheat,
    pub status: SupportStatus,
    /// How the Linux support is delivered.
    pub mode: Mode,
    /// Required Steam runtime app id (e.g. 1826330 for Proton EAC Runtime).
    #[serde(default)]
    pub required_steam_runtime: Option<u32>,
    /// Minimum Proton major version the developer tested, if any.
    #[serde(default)]
    pub min_proton: Option<String>,
    /// Public URL where the developer documents Linux support.
    #[serde(default)]
    pub reference_url: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Vendor's official Proton runtime (EAC/BattlEye via Steam runtime tool).
    ProtonRuntime,
    /// Native Linux anti-cheat client shipped with a native Linux build.
    NativeLinux,
    /// Server-side only; no client component required.
    ServerSide,
    /// Anti-cheat disabled / not enforced on Linux clients by developer choice.
    NotEnforcedOnLinux,
    /// Developer states Linux is blocked.
    Blocked,
}

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("parse: {0}")] Parse(#[from] toml::de::Error),
    #[error("unsupported spec_version {0} (supported: {SPEC_VERSION})")] Version(u32),
    #[error("invalid manifest: {0}")] Invalid(String),
}

pub fn parse(s: &str) -> Result<Manifest, ManifestError> {
    if s.len() > 64 * 1024 { return Err(ManifestError::Invalid("file too large".into())); }
    let m: Manifest = toml::from_str(s)?;
    if m.spec_version != SPEC_VERSION { return Err(ManifestError::Version(m.spec_version)); }
    for e in &m.entries {
        if let Some(u) = &e.reference_url
            && !u.starts_with("https://") { return Err(ManifestError::Invalid("reference_url must be https".into())); }
        if e.mode == Mode::Blocked && e.status != SupportStatus::Unsupported {
            return Err(ManifestError::Invalid("mode 'blocked' requires status 'unsupported'".into()));
        }
    }
    Ok(m)
}

/// Load from a game install dir. Ok(None) when no manifest exists.
pub fn load(install_dir: &Path) -> Result<Option<Manifest>, ManifestError> {
    match std::fs::read_to_string(install_dir.join(FILE_NAME)) {
        Ok(s) => parse(&s).map(Some),
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_valid() {
        let m = parse(r#"
spec_version = 1
[[entries]]
anticheat = "easy_anti_cheat"
status = "fully_supported"
mode = "proton_runtime"
required_steam_runtime = 1826330
reference_url = "https://example.com/linux"
"#).unwrap();
        assert_eq!(m.entries[0].anticheat, AntiCheat::EasyAntiCheat);
        assert_eq!(m.entries[0].required_steam_runtime, Some(1826330));
    }
    #[test]
    fn rejects_bad() {
        assert!(matches!(parse("spec_version = 2"), Err(ManifestError::Version(2))));
        assert!(parse("spec_version = 1\nextra = 1").is_err());
        assert!(parse("spec_version = 1\n[[entries]]\nanticheat=\"battleye\"\nstatus=\"fully_supported\"\nmode=\"blocked\"").is_err());
        assert!(parse("spec_version = 1\n[[entries]]\nanticheat=\"battleye\"\nstatus=\"unknown\"\nmode=\"proton_runtime\"\nreference_url=\"http://x\"").is_err());
    }
}
