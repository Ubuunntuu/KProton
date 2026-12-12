//! XDG Base Directory resolution. No external crate: the spec is small and we
//! want deterministic behaviour that tests can drive through env vars.
use std::path::PathBuf;

fn xdg(var: &str, home_fallback: &str) -> Option<PathBuf> {
    match std::env::var_os(var) {
        // Spec: relative paths are invalid and must be ignored.
        Some(v) if PathBuf::from(&v).is_absolute() => Some(PathBuf::from(v)),
        _ => home().map(|h| h.join(home_fallback)),
    }
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).filter(|p| p.is_absolute())
}
pub fn config_dir() -> Option<PathBuf> { xdg("XDG_CONFIG_HOME", ".config").map(|p| p.join("kproton")) }
pub fn data_dir() -> Option<PathBuf> { xdg("XDG_DATA_HOME", ".local/share").map(|p| p.join("kproton")) }
pub fn state_dir() -> Option<PathBuf> { xdg("XDG_STATE_HOME", ".local/state").map(|p| p.join("kproton")) }
pub fn cache_dir() -> Option<PathBuf> { xdg("XDG_CACHE_HOME", ".cache").map(|p| p.join("kproton")) }

/// Runtime dir for the IPC socket. Requires XDG_RUNTIME_DIR (user-owned, 0700
/// per spec); we deliberately do NOT fall back to /tmp, which is shared.
pub fn runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).map(|p| p.join("kproton"))
}
