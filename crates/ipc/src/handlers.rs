//! Request handlers shared by the daemon and the CLI's offline mode.
use crate::Request;
use kproton_core::Config;
use kproton_runtime::{cache, launch, profile::{Profile, ProfileStore}, proton, steam, wine};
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
    pub profile_id: String,
    pub has_profile: bool,
    pub shader_cache_bytes: Option<u64>,
    /// Compatibility summary from the local database (empty DB => "unknown").
    pub compat: Option<kproton_compatdb::Summary>,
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
    let store = ProfileStore::default_store();
    let db = open_db().ok();
    for r in steam::find_roots(&home, &cfg.extra_steam_roots) {
        let map = steam::compat_tool_mapping(&r);
        for lib in steam::library_folders(&r) {
            for app in steam::installed_apps(&lib) {
                if app.kind != steam::AppKind::Game { continue; }
                let t = map.iter().find(|(id, _)| *id == app.appid).map(|(_, n)| n.clone());
                let id = Profile::steam_id(app.appid);
                let has_profile = store.as_ref().is_some_and(|s| s.dir().join(format!("{id}.toml")).is_file());
                let shader_cache_bytes = cache::steam_app_cache(&lib, app.appid).map(|c| c.bytes);
                let compat = db.as_ref().and_then(|d| d.summary(app.appid).ok());
                out.push(GameEntry { app, steam_compat_tool: t, profile_id: id, has_profile, shader_cache_bytes, compat });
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

pub fn open_db() -> Result<kproton_compatdb::Db, String> {
    let p = kproton_core::paths::data_dir().ok_or("no data dir")?.join("compat.sqlite");
    kproton_compatdb::Db::open(&p).map_err(|e| e.to_string())
}

fn installed_steam_appids(cfg: &Config) -> Vec<u32> {
    let home = kproton_core::paths::home().unwrap_or_default();
    steam::find_roots(&home, &cfg.extra_steam_roots).iter()
        .flat_map(|r| steam::library_folders(r)).flat_map(|l| steam::installed_apps(&l)).map(|a| a.appid).collect()
}

fn db_evidence(db: &kproton_compatdb::Db, appid: u32) -> Vec<kproton_anticheat::assess::DbEvidence> {
    use kproton_anticheat::{Basis, SupportStatus};
    db.reports(appid).unwrap_or_default().into_iter().filter_map(|r| {
        let basis = match r.source.as_str() { "verified_test" => Basis::VerifiedTest, "community" => Basis::Community, _ => return None };
        Some(kproton_anticheat::assess::DbEvidence {
            anticheat: r.anticheat.as_deref().and_then(|a| serde_json::from_value(json!(a)).ok()),
            status: SupportStatus::parse(&r.status)?, basis, summary: r.notes,
        })
    }).collect()
}

fn anticheat_for(g: &GameEntry, installed: &[u32], db: Option<&kproton_compatdb::Db>) -> Value {
    use kproton_anticheat::{assess, detect, manifest};
    let scan = detect::scan(&g.app.install_dir);
    let (man, man_err) = match manifest::load(&g.app.install_dir) { Ok(m) => (m, None), Err(e) => (None, Some(e.to_string())) };
    let ev = db.map(|d| db_evidence(d, g.app.appid)).unwrap_or_default();
    let a = assess::assess(&assess::Inputs { detections: &scan.detections, manifest: man.as_ref(), db: &ev, installed_steam_apps: installed });
    json!({
        "appid": g.app.appid, "name": g.app.name,
        "overall": assess::overall(&a), "assessments": a,
        "detections": scan.detections, "entries_scanned": scan.entries_scanned, "scan_truncated": scan.truncated,
        "developer_manifest": man.is_some(), "manifest_error": man_err,
    })
}

fn fill_env(r: &mut kproton_compatdb::NewReport) {
    let sys = kproton_system::detect();
    let gfx = kproton_graphics::detect();
    r.distro.get_or_insert_with(|| sys.os.pretty_name.clone().unwrap_or(sys.os.name.clone()));
    r.kernel.get_or_insert(sys.kernel.release);
    if r.gpu.is_none() { r.gpu = gfx.gpus.first().map(|g| format!("{:?} {:04x}:{:04x}", g.vendor, g.vendor_id, g.device_id)); }
    if r.gpu_driver.is_none() { r.gpu_driver = gfx.nvidia_driver; }
}

fn wine_exports() -> (Option<std::path::PathBuf>, Option<std::collections::BTreeSet<String>>) {
    use kproton_kernel_research::scan;
    let dir = scan::find_wine_driver_dirs().into_iter().next();
    let ex = dir.as_deref().and_then(scan::wine_kernel_exports);
    (dir, ex)
}

fn require_abs(p: &std::path::Path) -> Result<(), String> {
    if p.is_absolute() { Ok(()) } else { Err("path must be absolute".into()) }
}

fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

fn key_path() -> Result<std::path::PathBuf, String> { Ok(kproton_core::paths::data_dir().ok_or("no data dir")?.join("keys/report-signing.key")) }

fn smoke_test(id: &str, duration_s: u64, stop_after: bool, cfg: &Config) -> Result<Value, String> {
    use kproton_runtime::{harness, profile::GameSource};
    if !(5..=3600).contains(&duration_s) { return Err("duration must be 5..=3600 seconds".into()); }
    let prof = get_profile(id, cfg)?;
    let plan = launch_plan(id, cfg)?;
    let started = now();
    let dir = kproton_core::paths::state_dir().ok_or("no state dir")?.join("tests");
    let game_log = dir.join(format!("game-{id}-{started}.log"));
    let launched = launch::execute(&plan, &game_log).map_err(|e| format!("failed to start: {e}"))?;
    let target = match prof.source { GameSource::Steam { appid } => harness::Target::SteamAppId(appid), GameSource::NonSteam { .. } => harness::Target::Pid(launched.pid) };
    let hcfg = harness::SmokeConfig { duration: std::time::Duration::from_secs(duration_s), stop_after, ..Default::default() };
    #[cfg(feature = "nvml")]
    let nv = kproton_graphics::nvidia::Nvml::init().ok();
    let result = harness::observe(target, &hcfg, || {
        #[cfg(feature = "nvml")]
        { nv.as_ref().map(|n| json!(n.sample().iter().map(|g| json!({"gpu": g.gpu_util_percent, "vram": g.vram_used_bytes})).collect::<Vec<_>>())) }
        #[cfg(not(feature = "nvml"))]
        { None }
    });
    let finished = now();
    let record = json!({
        "kproton_version": env!("CARGO_PKG_VERSION"), "profile": prof, "plan": plan, "started_at": started, "finished_at": finished,
        "system": kproton_system::detect(), "graphics": kproton_graphics::detect(), "game_output_log": game_log, "result": result,
    });
    let log = dir.join(format!("run-{id}-{started}.json"));
    std::fs::write(&log, serde_json::to_vec_pretty(&record).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let run_id = match prof.source {
        GameSource::Steam { appid } => Some(open_db()?.record_run(&kproton_compatdb::NewTestRun {
            steam_appid: appid, game_name: prof.name.clone(), profile_id: Some(prof.id.clone()),
            runtime: games(cfg).into_iter().find(|g| g.app.appid == appid).and_then(|g| g.steam_compat_tool).or(Some("steam-default".into())),
            started_at: started, finished_at: Some(finished), exit_code: None, log_path: log.display().to_string(),
            outcome: result.outcome.as_str().into(), notes: result.reason.clone(), result_json: serde_json::to_string(&result).ok(),
        }).map_err(|e| e.to_string())?),
        // The database keys games by Steam app id; non-Steam runs are logged but not recorded.
        GameSource::NonSteam { .. } => None,
    };
    Ok(json!({ "run_id": run_id, "log": log, "outcome": result.outcome, "reason": result.reason, "found_after_ms": result.found_after_ms,
               "ran_for_ms": result.ran_for_ms, "peak_rss_kib": result.peak_rss_kib, "stopped_by_harness": result.stopped_by_harness }))
}

fn store() -> Result<ProfileStore, String> { ProfileStore::default_store().ok_or_else(|| "no data directory ($HOME unset)".into()) }

pub fn get_profile(id: &str, cfg: &Config) -> Result<Profile, String> {
    let st = store()?;
    match st.load(id) {
        Ok(p) => Ok(p),
        Err(kproton_runtime::profile::ProfileError::NotFound(_)) => {
            // Default profile for an installed Steam game.
            let appid: u32 = id.strip_prefix("steam-").and_then(|n| n.parse().ok()).ok_or(format!("profile not found: {id}"))?;
            let g = games(cfg).into_iter().find(|g| g.app.appid == appid).ok_or(format!("Steam app {appid} is not installed"))?;
            Ok(Profile::new_steam(appid, &g.app.name))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn launch_plan(id: &str, cfg: &Config) -> Result<launch::LaunchPlan, String> {
    let p = get_profile(id, cfg)?;
    let home = kproton_core::paths::home().unwrap_or_default();
    let roots = steam::find_roots(&home, &cfg.extra_steam_roots);
    let prefix_root = kproton_core::paths::data_dir().ok_or("no data dir")?.join("prefixes");
    launch::plan(&p, &launch::LaunchContext { steam_root: roots.first().map(|r| r.as_path()), prefix_root: &prefix_root }).map_err(|e| e.to_string())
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
        Request::Profiles => {
            let (ok, bad) = store()?.list();
            Ok(json!({ "profiles": ok, "invalid": bad.into_iter().map(|(p, e)| json!({"path": p, "error": e})).collect::<Vec<_>>() }))
        }
        Request::GetProfile { id } => to(serde_json::to_value(get_profile(id, cfg)?)),
        Request::SaveProfile { profile } => { store()?.save(profile).map_err(|e| e.to_string())?; Ok(json!({"saved": profile.id})) }
        Request::DeleteProfile { id } => { store()?.delete(id).map_err(|e| e.to_string())?; Ok(json!({"deleted": id})) }
        Request::PlanLaunch { id } => to(serde_json::to_value(launch_plan(id, cfg)?)),
        Request::Launch { id } => {
            let plan = launch_plan(id, cfg)?;
            let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let log = kproton_core::paths::state_dir().ok_or("no state dir")?.join("logs").join(format!("launch-{id}-{ts}.log"));
            tracing::info!(id, program = %plan.program.display(), "launching");
            let l = launch::execute(&plan, &log).map_err(|e| format!("failed to start {}: {e}", plan.program.display()))?;
            Ok(json!({ "launched": l, "plan": plan }))
        }
        Request::AntiCheat { appid } => {
            let g = games(cfg).into_iter().find(|g| g.app.appid == *appid).ok_or(format!("Steam app {appid} is not installed"))?;
            Ok(anticheat_for(&g, &installed_steam_appids(cfg), open_db().ok().as_ref()))
        }
        Request::AntiCheatAll => {
            let installed = installed_steam_appids(cfg);
            let db = open_db().ok();
            Ok(Value::Array(games(cfg).iter().map(|g| anticheat_for(g, &installed, db.as_ref())).collect()))
        }
        Request::CompatReports { appid } => {
            let db = open_db()?;
            Ok(json!({ "summary": db.summary(*appid).map_err(|e| e.to_string())?, "reports": db.reports(*appid).map_err(|e| e.to_string())? }))
        }
        Request::AddReport { report } => {
            let mut r = report.clone();
            if r.source != "community" { return Err("only community reports can be submitted over IPC".into()); }
            fill_env(&mut r);
            let id = open_db()?.add_report(&r).map_err(|e| e.to_string())?;
            Ok(json!({ "report_id": id }))
        }
        Request::AnalyzeDriver { path } => {
            use kproton_kernel_research::{ntmap, pe};
            require_abs(path)?;
            let a = pe::analyze_file(path).map_err(|e| e.to_string())?;
            let (wdir, wex) = wine_exports();
            let research = ntmap::research(&a.imports, wex.as_ref());
            Ok(json!({ "path": path, "analysis": a, "research": research, "wine_reference": wdir }))
        }
        Request::ScanDrivers { dir } => {
            use kproton_kernel_research::{ntmap, pe, scan};
            require_abs(dir)?;
            let (_, wex) = wine_exports();
            let files = scan::find_sys_files(dir, 2000);
            let rows: Vec<Value> = files.iter().map(|f| match pe::analyze_file(f) {
                Ok(a) => {
                    let r = ntmap::research(&a.imports, wex.as_ref());
                    json!({ "path": f, "kind": a.kind, "models": a.driver_models, "machine": a.machine, "origin": a.origin,
                            "signed": a.has_embedded_signature, "kernel_imports": r.kernel_import_total,
                            "wine_exported": r.exported_by_wine_total, "worst_feasibility": r.worst_feasibility,
                            "privileged_apis": r.privileged_introspection_apis.len() })
                }
                Err(e) => json!({ "path": f, "error": e.to_string() }),
            }).collect();
            Ok(json!({ "dir": dir, "count": rows.len(), "drivers": rows }))
        }
        Request::SmokeTest { id, duration_s, stop_after } => smoke_test(id, *duration_s, *stop_after, cfg),
        Request::TestRuns { appid } => to(serde_json::to_value(open_db()?.runs(*appid).map_err(|e| e.to_string())?)),
        Request::VerifyRun { run_id, status, anticheat, notes } => {
            let id = open_db()?.verify_run(*run_id, status, anticheat.as_deref(), notes).map_err(|e| e.to_string())?;
            Ok(json!({ "report_id": id }))
        }
        Request::ReportKey => {
            let k = kproton_compatdb::bundle::load_or_create_key(&key_path()?).map_err(|e| e.to_string())?;
            let hexk: String = k.verifying_key().to_bytes().iter().map(|b| format!("{b:02x}")).collect();
            Ok(json!({ "public_key": hexk, "fingerprint": kproton_compatdb::bundle::fingerprint(&hexk) }))
        }
        Request::ExportReports { path } => {
            require_abs(path)?;
            if path.exists() { return Err(format!("{} already exists; refusing to overwrite", path.display())); }
            let k = kproton_compatdb::bundle::load_or_create_key(&key_path()?).map_err(|e| e.to_string())?;
            let b = open_db()?.export_bundle(&k, now()).map_err(|e| e.to_string())?;
            std::fs::write(path, serde_json::to_vec_pretty(&b).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            Ok(json!({ "path": path, "reports": b.payload.reports.len(), "signer": kproton_compatdb::bundle::fingerprint(&b.payload.signer) }))
        }
        Request::ImportReports { path } => {
            require_abs(path)?;
            let md = std::fs::metadata(path).map_err(|e| e.to_string())?;
            if md.len() > 32 << 20 { return Err("bundle file too large".into()); }
            let b: kproton_compatdb::bundle::Bundle = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|e| format!("not a report bundle: {e}"))?;
            let own = kproton_compatdb::bundle::load_or_create_key(&key_path()?).ok().map(|k| k.verifying_key());
            let (ins, dup) = open_db()?.import_bundle(&b, own.as_ref()).map_err(|e| e.to_string())?;
            Ok(json!({ "imported": ins, "duplicates": dup, "signer": kproton_compatdb::bundle::fingerprint(&b.payload.signer),
                       "note": "Imported reports are stored as unverified community reports." }))
        }
        Request::KernelCapabilities => {
            let mut v = serde_json::to_value(kproton_kernel_research::linux::detect()).map_err(|e| e.to_string())?;
            v["wine_driver_dirs"] = json!(kproton_kernel_research::scan::find_wine_driver_dirs());
            Ok(v)
        }
        Request::ShaderCaches => {
            let home = kproton_core::paths::home().unwrap_or_default();
            let per_game: Vec<_> = games(cfg).into_iter().filter_map(|g| g.shader_cache_bytes.map(|b| json!({"appid": g.app.appid, "name": g.app.name, "bytes": b}))).collect();
            Ok(json!({ "games": per_game, "driver": cache::driver_caches(&home) }))
        }
    }
}
