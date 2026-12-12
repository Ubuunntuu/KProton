//! Request handlers shared by the daemon and the CLI's offline mode.
use crate::Request;
use kproton_core::Config;
use kproton_runtime::{proton, steam, wine};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Serialize)]
pub struct RuntimesReport {
    pub steam_roots: Vec<std::path::PathBuf>,
    pub proton: Vec<proton::ProtonBuild>,
    pub wine: Vec<wine::WineInstall>,
}

#[derive(Debug, Serialize)]
pub struct GameEntry {
    #[serde(flatten)]
    pub app: steam::SteamApp,
    /// Compat tool explicitly selected in Steam for this app, if any.
    pub steam_compat_tool: Option<String>,
}

pub fn runtimes(cfg: &Config) -> RuntimesReport {
    let home = kproton_core::paths::home().unwrap_or_default();
    let roots = steam::find_roots(&home, &cfg.extra_steam_roots);
    let mut p = vec![];
    for r in &roots {
        p.extend(proton::compat_tools_d(&r.join("compatibilitytools.d"), proton::ProtonSource::CompatToolsD));
        for lib in steam::library_folders(r) { p.extend(proton::official(&lib)); }
    }
    for d in &cfg.extra_runtime_dirs { p.extend(proton::compat_tools_d(d, proton::ProtonSource::UserConfigured)); }
    p.sort_by(|a, b| a.path.cmp(&b.path)); p.dedup_by(|a, b| a.path == b.path);
    RuntimesReport { steam_roots: roots, proton: p, wine: wine::detect() }
}

pub fn games(cfg: &Config) -> Vec<GameEntry> {
    let home = kproton_core::paths::home().unwrap_or_default();
    let mut out = vec![];
    for r in steam::find_roots(&home, &cfg.extra_steam_roots) {
        let map = steam::compat_tool_mapping(&r);
        for lib in steam::library_folders(&r) {
            for app in steam::installed_apps(&lib) {
                if app.kind != steam::AppKind::Game { continue; }
                let t = map.iter().find(|(id, _)| *id == app.appid).map(|(_, n)| n.clone());
                out.push(GameEntry { app, steam_compat_tool: t });
            }
        }
    }
    out.sort_by_key(|g| g.app.appid); out.dedup_by_key(|g| g.app.appid);
    out
}

pub fn perf_sample() -> Value {
    use kproton_system::hardware::*;
    let a = read_cpu_times();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let b = read_cpu_times();
    #[allow(unused_mut)]
    let mut nv = json!(null);
    #[cfg(feature = "nvml")]
    { nv = json!(kproton_graphics::nvidia::Nvml::init().map(|n| n.sample()).ok()); }
    json!({ "cpu_percent": a.zip(b).and_then(|(a, b)| cpu_usage(a, b)), "memory": detect_mem(), "nvidia": nv })
}

pub fn handle(req: &Request, cfg: &Config) -> Result<Value, String> {
    let to = |r: Result<Value, serde_json::Error>| r.map_err(|e| e.to_string());
    match req {
        Request::Ping => Ok(json!({ "pong": true, "version": env!("CARGO_PKG_VERSION") })),
        Request::SystemReport => to(serde_json::to_value(kproton_system::detect())),
        Request::GraphicsReport => to(serde_json::to_value(kproton_graphics::detect())),
        Request::Runtimes => to(serde_json::to_value(runtimes(cfg))),
        Request::Games => to(serde_json::to_value(games(cfg))),
        Request::PerfSample => Ok(perf_sample()),
    }
}
