//! `kproton` CLI. Talks to kprotond if running, otherwise runs detection in-process.
use kproton_core::Config;
use kproton_ipc::{handlers, Request};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

const USAGE: &str = "usage: kproton <status|system|graphics|runtimes|games|perf> [--json] [--offline]";

fn via_daemon(req: &Request) -> Option<serde_json::Value> {
    let sock = kproton_core::paths::runtime_dir()?.join("kprotond.sock");
    let mut s = UnixStream::connect(sock).ok()?;
    let env = kproton_ipc::Envelope { v: kproton_ipc::PROTOCOL_VERSION, id: 1, body: req.clone() };
    writeln!(s, "{}", serde_json::to_string(&env).ok()?).ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    let v: serde_json::Value = serde_json::from_str(&line).ok()?;
    v.get("ok").and_then(|o| o.get("result")).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let offline = args.iter().any(|a| a == "--offline");
    let cmd = args.iter().find(|a| !a.starts_with("--")).map(String::as_str).unwrap_or("status");
    let req = match cmd {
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
        None => match handlers::handle(&req, &cfg) { Ok(v) => (v, "in-process"), Err(e) => { eprintln!("{e}"); std::process::exit(1) } },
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
