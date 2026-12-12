//! Automated smoke-test harness.
//!
//! A smoke test answers one narrow, reproducible question: "does the game start
//! and keep running for N seconds under this profile?". It records evidence (a
//! log with environment, timings, samples) but does NOT decide a support status;
//! a human verifies the run afterwards (`kproton verify`). Passing a smoke test
//! does not mean multiplayer, anti-cheat or gameplay work.
//!
//! Process discovery: for Steam launches the game is a child of the Steam client,
//! so we find it by the `SteamAppId` variable Steam sets in the game's
//! environment, reading only /proc/<pid>/environ of our own user's processes.
//! For direct launches we track the spawned PID.
//!
//! The harness never terminates the game unless `stop_after` is set.
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct SmokeConfig {
    pub duration: Duration,
    pub startup_timeout: Duration,
    pub poll: Duration,
    pub stop_after: bool,
}

impl Default for SmokeConfig {
    fn default() -> Self { Self { duration: Duration::from_secs(60), startup_timeout: Duration::from_secs(120), poll: Duration::from_millis(1000), stop_after: false } }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome { Pass, Fail, Inconclusive }

impl Outcome { pub fn as_str(self) -> &'static str { match self { Self::Pass => "pass", Self::Fail => "fail", Self::Inconclusive => "inconclusive" } } }

#[derive(Debug, Clone, Serialize)]
pub struct Sample { pub t_ms: u64, pub pids: usize, pub rss_kib: u64, pub extra: Option<serde_json::Value> }

#[derive(Debug, Clone, Serialize)]
pub struct SmokeResult {
    pub outcome: Outcome,
    pub reason: String,
    pub found_after_ms: Option<u64>,
    pub ran_for_ms: u64,
    pub pids_seen: Vec<u32>,
    pub peak_rss_kib: u64,
    pub samples: Vec<Sample>,
    pub stopped_by_harness: bool,
}

/// How to find the game's processes.
pub enum Target { SteamAppId(u32), Pid(u32) }

fn own_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").ok().map(|m| m.uid())
}

/// PIDs of this user's processes whose environment contains `SteamAppId=<appid>`.
pub fn pids_with_appid(proc_root: &Path, appid: u32, uid: Option<u32>) -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let needle = format!("SteamAppId={appid}");
    let Ok(rd) = std::fs::read_dir(proc_root) else { return vec![] };
    let mut v: Vec<u32> = rd.flatten().filter_map(|e| {
        let pid: u32 = e.file_name().to_str()?.parse().ok()?;
        if let Some(u) = uid && e.metadata().ok()?.uid() != u { return None; }
        let env = std::fs::read(e.path().join("environ")).ok()?;
        env.split(|b| *b == 0).any(|kv| kv == needle.as_bytes()).then_some(pid)
    }).collect();
    v.sort_unstable();
    v
}

fn alive(pid: u32) -> bool {
    // A zombie still has a /proc entry; treat state Z as dead.
    std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()
        .and_then(|s| s.rsplit_once(')').map(|(_, r)| !r.trim_start().starts_with('Z')))
        .unwrap_or(false)
}

fn rss_kib(pid: u32) -> u64 {
    std::fs::read_to_string(format!("/proc/{pid}/status")).ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()))
        .unwrap_or(0)
}

/// Run the observation loop. `sample_extra` is called each poll (e.g. NVML).
pub fn observe(target: Target, cfg: &SmokeConfig, mut sample_extra: impl FnMut() -> Option<serde_json::Value>) -> SmokeResult {
    let uid = own_uid();
    let start = Instant::now();
    let find = |t: &Target| -> Vec<u32> {
        match t { Target::SteamAppId(a) => pids_with_appid(Path::new("/proc"), *a, uid), Target::Pid(p) => if alive(*p) { vec![*p] } else { vec![] } }
    };
    let mut res = SmokeResult { outcome: Outcome::Inconclusive, reason: String::new(), found_after_ms: None, ran_for_ms: 0,
        pids_seen: vec![], peak_rss_kib: 0, samples: vec![], stopped_by_harness: false };

    // 1) wait for the game to appear
    let mut pids;
    loop {
        pids = find(&target);
        if !pids.is_empty() { break; }
        if start.elapsed() >= cfg.startup_timeout {
            res.outcome = Outcome::Fail;
            res.reason = format!("no game process appeared within {} s", cfg.startup_timeout.as_secs());
            return res;
        }
        std::thread::sleep(cfg.poll);
    }
    let found = Instant::now();
    res.found_after_ms = Some(start.elapsed().as_millis() as u64);

    // 2) watch it for `duration`
    loop {
        for p in &pids { if !res.pids_seen.contains(p) { res.pids_seen.push(*p); } }
        let rss: u64 = pids.iter().map(|p| rss_kib(*p)).sum();
        res.peak_rss_kib = res.peak_rss_kib.max(rss);
        res.samples.push(Sample { t_ms: found.elapsed().as_millis() as u64, pids: pids.len(), rss_kib: rss, extra: sample_extra() });
        if found.elapsed() >= cfg.duration {
            res.outcome = Outcome::Pass;
            res.reason = format!("game process ran for at least {} s", cfg.duration.as_secs());
            break;
        }
        std::thread::sleep(cfg.poll);
        pids = find(&target);
        if pids.is_empty() {
            res.outcome = Outcome::Fail;
            res.reason = format!("game exited after {:.1} s (before the {} s test window)", found.elapsed().as_secs_f64(), cfg.duration.as_secs());
            break;
        }
    }
    res.ran_for_ms = found.elapsed().as_millis() as u64;
    if cfg.stop_after && res.outcome == Outcome::Pass {
        for p in find(&target) {
            // SIGTERM only, to let the game shut down cleanly.
            terminate(p);
        }
        res.stopped_by_harness = true;
    }
    res
}

fn terminate(pid: u32) {
    // Use the `kill` utility rather than libc to keep this crate free of unsafe code.
    let _ = std::process::Command::new("kill").arg("-TERM").arg(pid.to_string()).status();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast(d: u64) -> SmokeConfig { SmokeConfig { duration: Duration::from_millis(d), startup_timeout: Duration::from_millis(300), poll: Duration::from_millis(50), stop_after: false } }

    #[test]
    fn pass_when_process_survives() {
        let mut c = std::process::Command::new("sleep").arg("5").spawn().unwrap();
        let r = observe(Target::Pid(c.id()), &fast(300), || None);
        assert_eq!(r.outcome, Outcome::Pass, "{}", r.reason);
        assert!(r.samples.len() >= 2);
        c.kill().unwrap(); c.wait().unwrap();
    }
    #[test]
    fn fail_when_process_exits_early() {
        let mut c = std::process::Command::new("sleep").arg("0.2").spawn().unwrap();
        let pid = c.id();
        std::thread::spawn(move || { let _ = c.wait(); });
        let r = observe(Target::Pid(pid), &fast(2000), || None);
        assert_eq!(r.outcome, Outcome::Fail);
        assert!(r.reason.contains("exited"));
    }
    #[test]
    fn steam_env_discovery() {
        let mut c = std::process::Command::new("sleep").arg("5").env("SteamAppId", "987654").spawn().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert!(pids_with_appid(Path::new("/proc"), 987654, own_uid()).contains(&c.id()));
        assert!(pids_with_appid(Path::new("/proc"), 987655, own_uid()).is_empty());
        let r = observe(Target::SteamAppId(987654), &fast(200), || Some(serde_json::json!({"gpu": 1})));
        assert_eq!(r.outcome, Outcome::Pass);
        c.kill().unwrap(); c.wait().unwrap();
    }
    #[test]
    fn fail_when_never_started() {
        let r = observe(Target::SteamAppId(1), &fast(100), || None);
        assert_eq!(r.outcome, Outcome::Fail);
    }
}
