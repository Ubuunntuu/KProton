//! User configuration (TOML). Unknown keys are rejected so typos surface
//! instead of being silently ignored; all values are validated after parsing.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("I/O error on {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("parse error in {path}: {source}")]
    Parse { path: PathBuf, source: toml::de::Error },
    #[error("invalid configuration: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub log_level: String,
    pub log_json: bool,
    /// Extra Steam roots to scan in addition to auto-detected ones.
    pub extra_steam_roots: Vec<PathBuf>,
    /// Extra directories containing custom Proton/Wine builds.
    pub extra_runtime_dirs: Vec<PathBuf>,
    pub monitoring: Monitoring,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Monitoring {
    /// Sampling interval while the performance page is open. Never polled otherwise.
    pub interval_ms: u64,
}

impl Default for Monitoring { fn default() -> Self { Self { interval_ms: 1000 } } }

impl Default for Config {
    fn default() -> Self {
        Self { log_level: "info".into(), log_json: false, extra_steam_roots: vec![], extra_runtime_dirs: vec![], monitoring: Monitoring::default() }
    }
}

const LEVELS: &[&str] = &["error", "warn", "info", "debug", "trace"];

impl Config {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !LEVELS.contains(&self.log_level.as_str()) {
            return Err(ConfigError::Invalid(format!("log_level must be one of {LEVELS:?}")));
        }
        if !(250..=60_000).contains(&self.monitoring.interval_ms) {
            return Err(ConfigError::Invalid("monitoring.interval_ms must be 250..=60000".into()));
        }
        for p in self.extra_steam_roots.iter().chain(&self.extra_runtime_dirs) {
            if !p.is_absolute() { return Err(ConfigError::Invalid(format!("path must be absolute: {}", p.display()))); }
        }
        Ok(())
    }

    pub fn parse(s: &str, path: &Path) -> Result<Self, ConfigError> {
        let c: Config = toml::from_str(s).map_err(|source| ConfigError::Parse { path: path.into(), source })?;
        c.validate()?;
        Ok(c)
    }

    /// Load from `path`; a missing file yields defaults (first run).
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(s) => Self::parse(&s, path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(source) => Err(ConfigError::Io { path: path.into(), source }),
        }
    }

    pub fn default_path() -> Option<PathBuf> { crate::paths::config_dir().map(|d| d.join("config.toml")) }

    /// Atomic save: write temp file in same dir, then rename.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        self.validate()?;
        let io = |source| ConfigError::Io { path: path.into(), source };
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir).map_err(io)?; }
        let tmp = path.with_extension("toml.tmp");
        let body = toml::to_string_pretty(self).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        std::fs::write(&tmp, body).map_err(io)?;
        std::fs::rename(&tmp, path).map_err(io)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_file_gives_defaults() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(Config::load(&d.path().join("none.toml")).unwrap(), Config::default());
    }
    #[test]
    fn roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("c/config.toml");
        let mut c = Config { log_level: "debug".into(), ..Config::default() };
        c.extra_runtime_dirs.push("/opt/proton".into());
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p).unwrap(), c);
    }
    #[test]
    fn rejects_unknown_keys_and_bad_values() {
        let p = Path::new("x");
        assert!(matches!(Config::parse("bogus = 1", p), Err(ConfigError::Parse { .. })));
        assert!(matches!(Config::parse("log_level = \"loud\"", p), Err(ConfigError::Invalid(_))));
        assert!(matches!(Config::parse("extra_steam_roots = [\"rel/path\"]", p), Err(ConfigError::Invalid(_))));
        assert!(matches!(Config::parse("[monitoring]\ninterval_ms = 1", p), Err(ConfigError::Invalid(_))));
    }
}
