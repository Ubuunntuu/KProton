//! Per-game profiles, stored as TOML in `$XDG_DATA_HOME/kproton/profiles/<id>.toml`.
//! Profiles live in KProton's own directory; game and Steam files are never written.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    #[error("invalid profile: {0}")] Invalid(String),
    #[error("profile not found: {0}")] NotFound(String),
    #[error("I/O: {0}")] Io(#[from] std::io::Error),
    #[error("parse: {0}")] Parse(#[from] toml::de::Error),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum GameSource {
    Steam { appid: u32 },
    /// A Windows executable outside Steam, run with Proton directly.
    NonSteam { exe: PathBuf, working_dir: Option<PathBuf> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DllMode {
    /// Native (game-supplied) DLL only.
    Native,
    /// Built-in (Wine) only.
    Builtin,
    NativeThenBuiltin,
    BuiltinThenNative,
    Disabled,
}

impl DllMode {
    fn wine(self) -> &'static str {
        match self { Self::Native => "n", Self::Builtin => "b", Self::NativeThenBuiltin => "n,b", Self::BuiltinThenNative => "b,n", Self::Disabled => "" }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Graphics {
    /// PROTON_USE_WINED3D=1: OpenGL-based D3D instead of DXVK/VKD3D-Proton.
    pub use_wined3d: bool,
    /// PROTON_ENABLE_NVAPI=1: exposes DXVK-NVAPI (DLSS/Reflex) on NVIDIA.
    pub enable_nvapi: bool,
    /// DXVK_HUD value, e.g. "fps,frametimes".
    pub dxvk_hud: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub source: GameSource,
    /// Proton build path for non-Steam launches. Steam games use Steam's own selection.
    #[serde(default)]
    pub proton: Option<PathBuf>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub dll_overrides: BTreeMap<String, DllMode>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub graphics: Graphics,
}

/// Environment variables a profile may not set: they inject code into the game
/// process or redirect the runtime, which is exactly what anti-cheat flags and a
/// malicious shared profile could abuse.
const FORBIDDEN_ENV: &[&str] = &["LD_PRELOAD", "LD_LIBRARY_PATH", "LD_AUDIT", "STEAM_COMPAT_DATA_PATH", "STEAM_COMPAT_CLIENT_INSTALL_PATH", "WINEPREFIX", "WINEDLLOVERRIDES", "PATH"];

pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn valid_env_name(k: &str) -> bool {
    !k.is_empty() && k.len() <= 128 && !k.as_bytes()[0].is_ascii_digit() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn valid_dll(d: &str) -> bool {
    (1..=64).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)) && !d.contains("..")
}

impl Profile {
    pub fn steam_id(appid: u32) -> String { format!("steam-{appid}") }

    pub fn new_steam(appid: u32, name: &str) -> Self {
        Self { id: Self::steam_id(appid), name: name.into(), source: GameSource::Steam { appid }, proton: None,
               env: BTreeMap::new(), dll_overrides: BTreeMap::new(), args: vec![], graphics: Graphics::default() }
    }

    pub fn validate(&self) -> Result<(), ProfileError> {
        let bad = |m: String| Err(ProfileError::Invalid(m));
        if !valid_id(&self.id) { return bad(format!("id '{}' must be 1-64 chars of [a-z0-9_-]", self.id)); }
        if self.name.trim().is_empty() || self.name.len() > 256 { return bad("name must be 1-256 chars".into()); }
        for (k, v) in &self.env {
            if !valid_env_name(k) { return bad(format!("invalid env var name '{k}'")); }
            if FORBIDDEN_ENV.contains(&k.as_str()) { return bad(format!("env var '{k}' may not be set by a profile")); }
            if v.contains('\0') || v.len() > 4096 { return bad(format!("invalid value for '{k}'")); }
        }
        for d in self.dll_overrides.keys() { if !valid_dll(d) { return bad(format!("invalid DLL name '{d}'")); } }
        if self.args.iter().any(|a| a.contains('\0')) { return bad("arguments may not contain NUL".into()); }
        if let Some(h) = &self.graphics.dxvk_hud
            && !h.bytes().all(|b| b.is_ascii_alphanumeric() || b",=.".contains(&b)) { return bad("invalid dxvk_hud".into()); }
        if let GameSource::NonSteam { exe, working_dir } = &self.source {
            if !exe.is_absolute() { return bad("exe must be an absolute path".into()); }
            if working_dir.as_ref().is_some_and(|w| !w.is_absolute()) { return bad("working_dir must be absolute".into()); }
        }
        if self.proton.as_ref().is_some_and(|p| !p.is_absolute()) { return bad("proton must be an absolute path".into()); }
        Ok(())
    }

    /// WINEDLLOVERRIDES value: "d3d11=n;dxgi=n,b".
    pub fn wine_dll_overrides(&self) -> Option<String> {
        (!self.dll_overrides.is_empty()).then(|| self.dll_overrides.iter().map(|(d, m)| format!("{d}={}", m.wine())).collect::<Vec<_>>().join(";"))
    }

    /// Full environment the profile contributes (user env + derived graphics/DLL vars).
    pub fn effective_env(&self) -> BTreeMap<String, String> {
        let mut e = self.env.clone();
        if self.graphics.use_wined3d { e.insert("PROTON_USE_WINED3D".into(), "1".into()); }
        if self.graphics.enable_nvapi { e.insert("PROTON_ENABLE_NVAPI".into(), "1".into()); }
        if let Some(h) = &self.graphics.dxvk_hud { e.insert("DXVK_HUD".into(), h.clone()); }
        if let Some(o) = self.wine_dll_overrides() { e.insert("WINEDLLOVERRIDES".into(), o); }
        e
    }
}

pub struct ProfileStore { dir: PathBuf }

impl ProfileStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self { Self { dir: dir.into() } }
    pub fn default_store() -> Option<Self> { kproton_core::paths::data_dir().map(|d| Self::new(d.join("profiles"))) }
    pub fn dir(&self) -> &Path { &self.dir }

    fn path(&self, id: &str) -> Result<PathBuf, ProfileError> {
        if !valid_id(id) { return Err(ProfileError::Invalid(format!("bad id '{id}'"))); }
        Ok(self.dir.join(format!("{id}.toml")))
    }

    pub fn load(&self, id: &str) -> Result<Profile, ProfileError> {
        let p = self.path(id)?;
        let s = std::fs::read_to_string(&p).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { ProfileError::NotFound(id.into()) } else { e.into() })?;
        let prof: Profile = toml::from_str(&s)?;
        if prof.id != id { return Err(ProfileError::Invalid("file name and id differ".into())); }
        prof.validate()?;
        Ok(prof)
    }

    pub fn save(&self, p: &Profile) -> Result<(), ProfileError> {
        p.validate()?;
        std::fs::create_dir_all(&self.dir)?;
        let path = self.path(&p.id)?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, toml::to_string_pretty(p).map_err(|e| ProfileError::Invalid(e.to_string()))?)?;
        std::fs::rename(tmp, path)?;
        Ok(())
    }

    pub fn delete(&self, id: &str) -> Result<(), ProfileError> {
        std::fs::remove_file(self.path(id)?).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { ProfileError::NotFound(id.into()) } else { e.into() })
    }

    /// All valid profiles; invalid files are reported, not silently dropped.
    pub fn list(&self) -> (Vec<Profile>, Vec<(PathBuf, String)>) {
        let (mut ok, mut bad) = (vec![], vec![]);
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return (ok, bad) };
        for e in rd.flatten() {
            let p = e.path();
            let Some(stem) = p.file_stem().and_then(|s| s.to_str()).filter(|_| p.extension().is_some_and(|x| x == "toml")) else { continue };
            match self.load(stem) { Ok(pr) => ok.push(pr), Err(err) => bad.push((p, err.to_string())) }
        }
        ok.sort_by(|a, b| a.id.cmp(&b.id));
        (ok, bad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Profile {
        let mut p = Profile::new_steam(730, "Counter-Strike 2");
        p.env.insert("DXVK_ASYNC".into(), "1".into());
        p.dll_overrides.insert("dxgi".into(), DllMode::NativeThenBuiltin);
        p.dll_overrides.insert("d3d11".into(), DllMode::Native);
        p.graphics.enable_nvapi = true;
        p
    }
    #[test]
    fn effective_env() {
        let e = sample().effective_env();
        assert_eq!(e["WINEDLLOVERRIDES"], "d3d11=n;dxgi=n,b");
        assert_eq!(e["PROTON_ENABLE_NVAPI"], "1");
        assert_eq!(e["DXVK_ASYNC"], "1");
    }
    #[test]
    fn validation() {
        let mut p = sample(); p.env.insert("LD_PRELOAD".into(), "/tmp/x.so".into());
        assert!(p.validate().is_err());
        let mut p = sample(); p.env.insert("1BAD".into(), "x".into()); assert!(p.validate().is_err());
        let mut p = sample(); p.dll_overrides.insert("../evil".into(), DllMode::Native); assert!(p.validate().is_err());
        let mut p = sample(); p.id = "Bad/Id".into(); assert!(p.validate().is_err());
        let mut p = sample(); p.source = GameSource::NonSteam { exe: "game.exe".into(), working_dir: None }; assert!(p.validate().is_err());
        assert!(sample().validate().is_ok());
    }
    #[test]
    fn store_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let s = ProfileStore::new(d.path());
        s.save(&sample()).unwrap();
        assert_eq!(s.load("steam-730").unwrap(), sample());
        std::fs::write(d.path().join("broken.toml"), "nope").unwrap();
        let (ok, bad) = s.list();
        assert_eq!(ok.len(), 1); assert_eq!(bad.len(), 1);
        assert!(matches!(s.load("../etc"), Err(ProfileError::Invalid(_))));
        s.delete("steam-730").unwrap();
        assert!(matches!(s.load("steam-730"), Err(ProfileError::NotFound(_))));
    }
}
