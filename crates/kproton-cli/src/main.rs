//! `kproton` CLI. Talks to kprotond if running, otherwise runs detection in-process.
use kproton_core::Config;
use kproton_ipc::{handlers, Request};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

const USAGE: &str = "usage: kproton [--json] [--offline] <command>
  status | system | graphics | runtimes | games | perf | caches
  profiles                 list stored profiles
  profile <id>             show profile (default for steam-<appid>)
  profile-import <file>    validate and store a profile TOML
  plan <id>                show what launching would run (no side effects)
  launch <id>              launch the game
  anticheat [appid]        detect + assess anti-cheat (all games if no appid)
  reports <appid>          compatibility reports from the local database
  report <appid> <status> <notes...>
                           add a COMMUNITY report (status: fully_supported |
                           supported_with_developer_configuration | partially_supported |
                           unsupported | unknown); env is filled in automatically
  driver <file.sys>        static PE analysis + NT→Linux research map (never executed)
  drivers <dir>            analyse every .sys under a directory
  kernel                   Linux kernel capabilities
  test <id> [secs] [--stop]  smoke test: launch, check it runs <secs> (default 60);
                           --stop sends SIGTERM to the game afterwards
  runs [appid]             recorded test runs
  verify <run_id> <status> <notes...>
                           assess a recorded run -> verified_test report
  export-reports <file>    write a signed bundle of your local reports
  import-reports <file>    import a bundle (stored as unverified community reports)
  report-key               show your report-signing key fingerprint
  manifest-check <file>    validate a kproton-anticheat.toml (developer SDK)
  schemas <dir>            write JSON Schemas (IPC, manifest, profile) to <dir>";

fn via_daemon(req: &Request) -> Option<serde_json::Value> {
    let sock = kproton_core::paths::runtime_dir()?.join("kprotond.sock");
    let mut s = UnixStream::connect(sock).ok()?;
    let env = kproton_ipc::Envelope { v: kproton_ipc::PROTOCOL_VERSION, id: 1, body: req.clone() };
    writeln!(s, "{}", serde_json::to_string(&env).ok()?).ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    let v: serde_json::Value = serde_json::from_str(&line).ok()?;
    if let Some(e) = v.get("error") { eprintln!("error: {}", e["message"].as_str().unwrap_or("unknown")); std::process::exit(1) }
    v.get("ok").and_then(|o| o.get("result")).cloned()
}

fn toml_parse(s: &str) -> kproton_runtime::profile::Profile {
    match toml::from_str::<kproton_runtime::profile::Profile>(s) {
        Ok(p) => match p.validate() { Ok(()) => p, Err(e) => { eprintln!("{e}"); std::process::exit(1) } },
        Err(e) => { eprintln!("parse error: {e}"); std::process::exit(1) }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let offline = args.iter().any(|a| a == "--offline");
    let pos: Vec<&str> = args.iter().filter(|a| !a.starts_with("--")).map(String::as_str).collect();
    let cmd = pos.first().copied().unwrap_or("status");
    let arg = |n: &str| pos.get(1).map(|s| s.to_string()).unwrap_or_else(|| { eprintln!("missing <{n}>\n{USAGE}"); std::process::exit(2) });
    // Offline-only developer tools.
    match cmd {
        "manifest-check" => {
            let f = arg("file");
            let s = std::fs::read_to_string(&f).unwrap_or_else(|e| { eprintln!("{f}: {e}"); std::process::exit(1) });
            match kproton_anticheat::manifest::parse(&s) {
                Ok(m) => {
                    println!("OK: {} entr{} (spec v{})", m.entries.len(), if m.entries.len() == 1 { "y" } else { "ies" }, m.spec_version);
                    for e in &m.entries { println!("  {} -> {} via {:?}", e.anticheat.display(), e.status.as_str(), e.mode); }
                    return;
                }
                Err(e) => { eprintln!("INVALID: {e}"); std::process::exit(1) }
            }
        }
        "schemas" => {
            let d = std::path::PathBuf::from(arg("dir"));
            std::fs::create_dir_all(&d).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
            for (name, v) in kproton_ipc::schemas() {
                std::fs::write(d.join(name), serde_json::to_string_pretty(&v).unwrap() + "\n").unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
                println!("wrote {}", d.join(name).display());
            }
            return;
        }
        _ => {}
    }
    let req = match cmd {
        "profiles" => Request::Profiles,
        "profile" => Request::GetProfile { id: arg("id") },
        "plan" => Request::PlanLaunch { id: arg("id") },
        "launch" => Request::Launch { id: arg("id") },
        "caches" => Request::ShaderCaches,
        "kernel" => Request::KernelCapabilities,
        "test" => Request::SmokeTest { id: arg("id"), duration_s: pos.get(2).and_then(|s| s.parse().ok()).unwrap_or(60), stop_after: args.iter().any(|a| a == "--stop") },
        "runs" => Request::TestRuns { appid: pos.get(1).and_then(|s| s.parse().ok()) },
        "verify" => {
            let run_id = arg("run_id").parse().unwrap_or_else(|_| { eprintln!("bad run id"); std::process::exit(2) });
            let (Some(status), notes) = (pos.get(2), pos.get(3..).map(|n| n.join(" ")).unwrap_or_default()) else { eprintln!("{USAGE}"); std::process::exit(2) };
            Request::VerifyRun { run_id, status: status.to_string(), anticheat: None, notes }
        }
        "export-reports" => Request::ExportReports { path: std::path::absolute(arg("file")).unwrap_or_default() },
        "import-reports" => Request::ImportReports { path: std::path::absolute(arg("file")).unwrap_or_default() },
        "report-key" => Request::ReportKey,
        "driver" => Request::AnalyzeDriver { path: std::path::absolute(arg("file")).unwrap_or_default() },
        "drivers" => Request::ScanDrivers { dir: std::path::absolute(arg("dir")).unwrap_or_default() },
        "anticheat" => match pos.get(1) {
            Some(a) => Request::AntiCheat { appid: a.parse().unwrap_or_else(|_| { eprintln!("bad appid"); std::process::exit(2) }) },
            None => Request::AntiCheatAll,
        },
        "reports" => Request::CompatReports { appid: arg("appid").parse().unwrap_or_else(|_| { eprintln!("bad appid"); std::process::exit(2) }) },
        "report" => {
            let appid: u32 = arg("appid").parse().unwrap_or_else(|_| { eprintln!("bad appid"); std::process::exit(2) });
            let (Some(status), notes) = (pos.get(2), pos.get(3..).map(|n| n.join(" ")).unwrap_or_default()) else { eprintln!("{USAGE}"); std::process::exit(2) };
            let name = handlers::games(&Config::default()).into_iter().find(|g| g.app.appid == appid).map(|g| g.app.name).unwrap_or_else(|| format!("App {appid}"));
            Request::AddReport { report: kproton_compatdb::NewReport { steam_appid: appid, game_name: name, source: "community".into(), status: status.to_string(),
                anticheat: None, runtime: None, distro: None, kernel: None, gpu: None, gpu_driver: None, notes, evidence: None } }
        }
        "profile-import" => {
            let f = arg("file");
            let s = std::fs::read_to_string(&f).unwrap_or_else(|e| { eprintln!("{f}: {e}"); std::process::exit(1) });
            let profile = toml_parse(&s);
            Request::SaveProfile { profile }
        }
        "status" | "system" => Request::SystemReport,
        "graphics" => Request::GraphicsReport,
        "runtimes" => Request::Runtimes,
        "games" => Request::Games,
        "perf" => Request::PerfSample,
        "ping" => Request::Ping,
        _ => { eprintln!("{USAGE}"); std::process::exit(2) }
    };
    let cfg = match Config::default_path().map(|p| Config::load(&p)) {
        Some(Err(e)) => { eprintln!("config error: {e}"); std::process::exit(1) }
        Some(Ok(c)) => c, None => Config::default(),
    };
    let (v, src) = match (!offline).then(|| via_daemon(&req)).flatten() {
        Some(v) => (v, "kprotond"),
        None => match handlers::handle(&req, &cfg) { Ok(v) => (v, "in-process"), Err(e) => { eprintln!("error: {e}"); std::process::exit(1) } },
    };
    if json || cmd != "status" {
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
        return;
    }
    // Human summary for `status`.
    let g = handlers::handle(&Request::GraphicsReport, &cfg).unwrap_or_default();
    let r = handlers::handle(&Request::Runtimes, &cfg).unwrap_or_default();
    let n_games = handlers::games(&cfg).len();
    let s = |v: &serde_json::Value| v.as_str().map(String::from).unwrap_or_else(|| "unknown".into());
    println!("KProton {} (data source: {src})", env!("CARGO_PKG_VERSION"));
    println!("  OS:        {}", s(&v["os"]["pretty_name"]));
    println!("  Kernel:    {}  lockdown={} secure_boot={} ntsync={}", s(&v["kernel"]["release"]), v["kernel"]["lockdown"], v["kernel"]["secure_boot"], v["kernel"]["features"]["ntsync"]);
    println!("  Session:   {} / {}", s(&v["session"]["session_type"]), s(&v["session"]["desktop"]));
    println!("  CPU:       {}", s(&v["cpu"]["model"]));
    for gpu in g["gpus"].as_array().into_iter().flatten() {
        println!("  GPU:       {} {:04x}:{:04x} driver={}", s(&gpu["vendor"]), gpu["vendor_id"].as_u64().unwrap_or(0), gpu["device_id"].as_u64().unwrap_or(0), s(&gpu["kernel_driver"]));
    }
    println!("  NVIDIA:    {}", s(&g["nvidia_driver"]));
    println!("  Vulkan:    {} ICD manifest(s) installed", g["vulkan_icds"].as_array().map_or(0, |a| a.len()));
    for w in r["wine"].as_array().into_iter().flatten() { println!("  Wine:      {} ({})", s(&w["version"]), s(&w["variant"])); }
    for p in r["proton"].as_array().into_iter().flatten() {
        println!("  Proton:    {} [{}] dxvk={} vkd3d={}", s(&p["display_name"]), s(&p["version"]), p["has_dxvk"], p["has_vkd3d_proton"]);
    }
    println!("  Games:     {n_games} installed Steam game(s)");
}
