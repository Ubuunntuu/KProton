use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
pub struct SessionInfo {
    pub session_type: Option<String>,
    pub desktop: Option<String>,
    pub wayland_display: bool,
    pub x11_display: bool,
    pub systemd: bool,
    pub in_flatpak: bool,
    pub pipewire: bool,
}

pub fn detect() -> SessionInfo {
    let env = |k| std::env::var(k).ok().filter(|s| !s.is_empty());
    let rt = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
    SessionInfo {
        session_type: env("XDG_SESSION_TYPE"),
        desktop: env("XDG_CURRENT_DESKTOP"),
        wayland_display: env("WAYLAND_DISPLAY").is_some(),
        x11_display: env("DISPLAY").is_some(),
        systemd: std::path::Path::new("/run/systemd/system").is_dir(),
        in_flatpak: std::path::Path::new("/.flatpak-info").exists(),
        pipewire: rt.is_some_and(|r| r.join("pipewire-0").exists()),
    }
}
