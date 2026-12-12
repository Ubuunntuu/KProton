//! Launch planning (pure, testable) and execution.
//!
//! Steam games are launched through the running Steam client (`steam -applaunch`)
//! so Steam's own Proton selection, Steam Linux Runtime container and the
//! official EAC/BattlEye runtimes apply unchanged. Steam does NOT pass our
//! environment to the game in that mode, so for Steam games KProton produces the
//! equivalent "Launch Options" string for the user to paste; it never edits
//! Steam's localconfig.vdf.
//!
//! Non-Steam games run via `<proton>/proton run <exe>` with a per-game prefix in
//! KProton's data dir. LIMITATION: this runs Proton outside the Steam Linux
//! Runtime container; umu-launcher integration (planned) fixes that.
use crate::profile::{GameSource, Profile};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Environment actually applied to the spawned process.
    pub env: BTreeMap<String, String>,
    pub cwd: Option<PathBuf>,
    /// For Steam games: what to paste into Steam > Properties > Launch Options
    /// to get this profile's env/args. None if the profile adds nothing.
    pub steam_launch_options: Option<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum LaunchError {
    #[error("no Proton build selected for this non-Steam game")] NoProton,
    #[error("Proton build not found at {0}")] ProtonMissing(PathBuf),
    #[error("executable not found: {0}")] ExeMissing(PathBuf),
    #[error("invalid profile: {0}")] Invalid(String),
}

pub struct LaunchContext<'a> {
    /// Steam root (required by the proton script even outside Steam).
    pub steam_root: Option<&'a Path>,
    /// Where per-game prefixes live, e.g. ~/.local/share/kproton/prefixes.
    pub prefix_root: &'a Path,
}

/// POSIX shell single-quoting for display strings.
pub fn shell_quote(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-./=,:@%+".contains(&b)) { return s.into(); }
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn plan(p: &Profile, ctx: &LaunchContext) -> Result<LaunchPlan, LaunchError> {
    p.validate().map_err(|e| LaunchError::Invalid(e.to_string()))?;
    let env = p.effective_env();
    match &p.source {
        GameSource::Steam { appid } => {
            let mut opts: Vec<String> = env.iter().map(|(k, v)| format!("{k}={}", shell_quote(v))).collect();
            let has_extra = !opts.is_empty() || !p.args.is_empty();
            opts.push("%command%".into());
            opts.extend(p.args.iter().map(|a| shell_quote(a)));
            let mut notes = vec!["Launched via the Steam client; Steam's selected compatibility tool is used.".to_string()];
            if !env.is_empty() { notes.push("Steam does not forward KProton's environment; paste the launch options into Steam to apply it.".into()); }
            Ok(LaunchPlan {
                program: "steam".into(),
                args: vec!["-applaunch".into(), appid.to_string()],
                env: BTreeMap::new(), cwd: None,
                steam_launch_options: has_extra.then(|| opts.join(" ")),
                notes,
            })
        }
        GameSource::NonSteam { exe, working_dir } => {
            let proton_dir = p.proton.as_ref().ok_or(LaunchError::NoProton)?;
            let script = proton_dir.join("proton");
            if !script.is_file() { return Err(LaunchError::ProtonMissing(proton_dir.clone())); }
            if !exe.is_file() { return Err(LaunchError::ExeMissing(exe.clone())); }
            let mut env = env;
            let prefix = ctx.prefix_root.join(&p.id);
            env.insert("STEAM_COMPAT_DATA_PATH".into(), prefix.display().to_string());
            let mut notes = vec!["Runs Proton outside the Steam Linux Runtime container (umu-launcher support is planned).".to_string()];
            match ctx.steam_root {
                Some(r) => { env.insert("STEAM_COMPAT_CLIENT_INSTALL_PATH".into(), r.display().to_string()); }
                None => notes.push("No Steam installation found; some Proton features may not work.".into()),
            }
            let mut args = vec!["run".to_string(), exe.display().to_string()];
            args.extend(p.args.iter().cloned());
            Ok(LaunchPlan {
                program: script, args, env,
                cwd: working_dir.clone().or_else(|| exe.parent().map(Path::to_path_buf)),
                steam_launch_options: None, notes,
            })
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Launched { pub pid: u32, pub log: PathBuf }

/// Spawn the plan in its own process group with output going to `log`. A reaper
/// thread waits on the child so no zombies are left and records the exit status.
pub fn execute(plan: &LaunchPlan, log: &Path) -> std::io::Result<Launched> {
    use std::os::unix::process::CommandExt;
    if let Some(d) = log.parent() { std::fs::create_dir_all(d)?; }
    if let Some(prefix) = plan.env.get("STEAM_COMPAT_DATA_PATH") { std::fs::create_dir_all(prefix)?; }
    let out = std::fs::File::create(log)?;
    let mut cmd = std::process::Command::new(&plan.program);
    cmd.args(&plan.args).envs(&plan.env).stdin(std::process::Stdio::null())
        .stdout(out.try_clone()?).stderr(out).process_group(0);
    if let Some(c) = &plan.cwd { cmd.current_dir(c); }
    let mut child = cmd.spawn()?;
    let pid = child.id();
    let logp = log.to_path_buf();
    std::thread::spawn(move || {
        let st = child.wait();
        tracing::info!(pid, status = ?st, log = %logp.display(), "game process exited");
    });
    Ok(Launched { pid, log: log.to_path_buf() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::*;

    #[test]
    fn quoting() {
        assert_eq!(shell_quote("fps,frametimes"), "fps,frametimes");
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        assert_eq!(shell_quote(""), "''");
    }

    #[test]
    fn steam_plan() {
        let mut p = Profile::new_steam(730, "CS2");
        let ctx = LaunchContext { steam_root: None, prefix_root: Path::new("/p") };
        let pl = plan(&p, &ctx).unwrap();
        assert_eq!(pl.args, vec!["-applaunch", "730"]);
        assert!(pl.steam_launch_options.is_none());
        p.graphics.dxvk_hud = Some("fps".into());
        p.args.push("-novid".into());
        let pl = plan(&p, &ctx).unwrap();
        assert_eq!(pl.steam_launch_options.as_deref(), Some("DXVK_HUD=fps %command% -novid"));
        assert!(pl.env.is_empty());
    }

    #[test]
    fn nonsteam_plan() {
        let d = tempfile::tempdir().unwrap();
        let proton = d.path().join("GE"); std::fs::create_dir_all(&proton).unwrap();
        std::fs::write(proton.join("proton"), "").unwrap();
        let exe = d.path().join("game/Game.exe"); std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "MZ").unwrap();
        let mut p = Profile::new_steam(1, "x");
        p.id = "my-game".into();
        p.source = GameSource::NonSteam { exe: exe.clone(), working_dir: None };
        let ctx = LaunchContext { steam_root: Some(Path::new("/steam")), prefix_root: Path::new("/prefixes") };
        assert_eq!(plan(&p, &ctx), Err(LaunchError::NoProton));
        p.proton = Some(d.path().join("missing"));
        assert!(matches!(plan(&p, &ctx), Err(LaunchError::ProtonMissing(_))));
        p.proton = Some(proton.clone());
        let pl = plan(&p, &ctx).unwrap();
        assert_eq!(pl.program, proton.join("proton"));
        assert_eq!(pl.args[0], "run");
        assert_eq!(pl.env["STEAM_COMPAT_DATA_PATH"], "/prefixes/my-game");
        assert_eq!(pl.env["STEAM_COMPAT_CLIENT_INSTALL_PATH"], "/steam");
        assert_eq!(pl.cwd.as_deref(), exe.parent());
    }

    #[test]
    fn execute_captures_output() {
        let d = tempfile::tempdir().unwrap();
        let pl = LaunchPlan { program: "/bin/sh".into(), args: vec!["-c".into(), "echo hi-$KP_T".into()],
            env: [("KP_T".to_string(), "ok".to_string())].into(), cwd: None, steam_launch_options: None, notes: vec![] };
        let l = execute(&pl, &d.path().join("logs/x.log")).unwrap();
        assert!(l.pid > 0);
        for _ in 0..50 { if std::fs::read_to_string(&l.log).unwrap_or_default().contains("hi-ok") { return; } std::thread::sleep(std::time::Duration::from_millis(20)); }
        panic!("log never contained output");
    }
}
