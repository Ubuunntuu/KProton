//! Combine evidence into a per-anti-cheat assessment. Precedence:
//! verified test > developer manifest > community report > documented vendor
//! architecture > unknown. Lower-precedence evidence never overrides higher.
use crate::detect::Detection;
use crate::manifest::{Manifest, Mode};
use crate::{AntiCheat, Basis, SupportStatus};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq)]
pub struct DbEvidence { pub anticheat: Option<AntiCheat>, pub status: SupportStatus, pub basis: Basis, pub summary: String }

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Level { Info, Warning, Error }

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Diagnostic { pub level: Level, pub message: String }

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Assessment {
    pub anticheat: AntiCheat,
    pub name: &'static str,
    pub status: SupportStatus,
    pub basis: Basis,
    pub explanation: String,
    pub requirements: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
}

pub struct Inputs<'a> {
    pub detections: &'a [Detection],
    pub manifest: Option<&'a Manifest>,
    pub db: &'a [DbEvidence],
    pub installed_steam_apps: &'a [u32],
}

fn baseline(ac: AntiCheat) -> (SupportStatus, Basis, String, Vec<String>) {
    match ac {
        AntiCheat::EasyAntiCheat => (SupportStatus::Unknown, Basis::None,
            "Easy Anti-Cheat has an official Linux/Proton module, but each game's developer must enable it. Game files alone cannot show whether this game has done so.".into(),
            vec!["Developer must enable Linux/Proton support for this title in Epic Online Services".into(),
                 "Steam's \"Proton EasyAntiCheat Runtime\" (app 1826330)".into()]),
        AntiCheat::BattlEye => (SupportStatus::Unknown, Basis::None,
            "BattlEye has official Proton support, but each game's developer must enable it with BattlEye.".into(),
            vec!["Developer must request/enable Proton support with BattlEye".into(),
                 "Steam's \"Proton BattlEye Runtime\" (app 1161040)".into()]),
        AntiCheat::RiotVanguard => (SupportStatus::Unsupported, Basis::VendorArchitecture,
            "Vanguard requires its Windows kernel driver (vgk.sys) loaded at boot. Riot provides no Linux client, and Wine cannot load Windows kernel drivers.".into(),
            vec!["A Linux-native Vanguard component from Riot".into()]),
        AntiCheat::Vac => (SupportStatus::Unknown, Basis::None,
            "VAC is Valve's server-side and in-game system, and Valve runs it under Proton. Per-game status still needs evidence.".into(),
            vec![]),
        AntiCheat::Ricochet => (SupportStatus::Unknown, Basis::None,
            "RICOCHET includes a Windows kernel-level driver. No official Linux/Proton mechanism is known, so support depends on Activision.".into(),
            vec!["Vendor-provided Linux support".into()]),
        AntiCheat::EaJavelin | AntiCheat::NprotectGameGuard | AntiCheat::Xigncode3 => (SupportStatus::Unknown, Basis::None,
            format!("{} uses Windows kernel-level components. No official Linux/Proton mechanism is known, so support depends on the vendor and developer.", ac.display()),
            vec!["Vendor-provided Linux support".into()]),
    }
}

pub fn assess(inp: &Inputs) -> Vec<Assessment> {
    let mut acs: Vec<AntiCheat> = inp.detections.iter().map(|d| d.anticheat).collect();
    // Anti-cheats known only from manifest or DB (e.g. RICOCHET-style, not file-detectable) are added too.
    if let Some(m) = inp.manifest { acs.extend(m.entries.iter().map(|e| e.anticheat)); }
    acs.extend(inp.db.iter().filter_map(|e| e.anticheat));
    acs.sort(); acs.dedup();

    acs.into_iter().map(|ac| {
        let (mut status, mut basis, mut explanation, mut requirements) = baseline(ac);
        let mut diagnostics = vec![];
        let det = inp.detections.iter().find(|d| d.anticheat == ac);
        let db_for = |b: Basis| inp.db.iter().find(|e| e.basis == b && e.anticheat.is_none_or(|a| a == ac));
        let man = inp.manifest.and_then(|m| m.entries.iter().find(|e| e.anticheat == ac));

        if let Some(e) = db_for(Basis::VerifiedTest) {
            status = e.status; basis = Basis::VerifiedTest; explanation = format!("Verified test: {}", e.summary);
        } else if let Some(e) = man {
            status = e.status; basis = Basis::DeveloperManifest;
            explanation = format!("Declared by the developer (mode: {:?}).{}", e.mode, e.notes.as_ref().map(|n| format!(" {n}")).unwrap_or_default());
            if e.mode == Mode::ProtonRuntime { requirements.retain(|r| !r.starts_with("Developer must")); }
        } else if let Some(e) = db_for(Basis::Community) {
            status = e.status; basis = Basis::Community; explanation = format!("Community report (unverified): {}", e.summary);
        }

        if let Some(d) = det {
            if !d.linux_modules.is_empty() {
                diagnostics.push(Diagnostic { level: Level::Info, message: format!("{} Linux module file(s) are shipped with the game. This suggests Linux support was prepared, but doesn't prove it's enabled.", d.linux_modules.len()) });
            }
        } else {
            diagnostics.push(Diagnostic { level: Level::Info, message: "Not detected in game files; known from manifest or database only.".into() });
        }
        let required_runtime = man.and_then(|m| m.required_steam_runtime).or(ac.steam_runtime_appid());
        if let Some(rt) = required_runtime
            && !inp.installed_steam_apps.contains(&rt) {
                diagnostics.push(Diagnostic { level: if man.is_some() { Level::Warning } else { Level::Info },
                    message: format!("Steam app {rt} (anti-cheat runtime) is not installed. Steam installs it automatically for games that enable Proton support.") });
            }
        if status == SupportStatus::Unsupported {
            diagnostics.push(Diagnostic { level: Level::Error, message: "Online play that enforces this anti-cheat is not expected to work on Linux. KProton will not bypass it.".into() });
        }
        Assessment { anticheat: ac, name: ac.display(), status, basis, explanation, requirements, diagnostics }
    }).collect()
}

/// Overall game status: the worst status among detected anti-cheats (if none,
/// anti-cheat is not a factor and the caller uses general compatibility data).
pub fn overall(a: &[Assessment]) -> Option<SupportStatus> {
    let rank = |s: SupportStatus| match s {
        SupportStatus::Unsupported => 0, SupportStatus::Unknown => 1, SupportStatus::PartiallySupported => 2,
        SupportStatus::SupportedWithDeveloperConfiguration => 3, SupportStatus::FullySupported => 4,
    };
    a.iter().map(|x| x.status).min_by_key(|s| rank(*s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest;
    fn det(ac: AntiCheat) -> Detection { Detection { anticheat: ac, name: ac.display(), evidence: vec![], linux_modules: vec![], product_id: None } }

    #[test]
    fn baseline_without_evidence_is_unknown() {
        let d = [det(AntiCheat::EasyAntiCheat)];
        let a = assess(&Inputs { detections: &d, manifest: None, db: &[], installed_steam_apps: &[] });
        assert_eq!(a[0].status, SupportStatus::Unknown);
        assert_eq!(a[0].basis, Basis::None);
    }
    #[test]
    fn vanguard_unsupported_by_architecture() {
        let d = [det(AntiCheat::RiotVanguard)];
        let a = assess(&Inputs { detections: &d, manifest: None, db: &[], installed_steam_apps: &[] });
        assert_eq!(a[0].status, SupportStatus::Unsupported);
        assert_eq!(a[0].basis, Basis::VendorArchitecture);
        assert_eq!(overall(&a), Some(SupportStatus::Unsupported));
    }
    #[test]
    fn precedence() {
        let d = [det(AntiCheat::EasyAntiCheat)];
        let m = manifest::parse("spec_version=1\n[[entries]]\nanticheat=\"easy_anti_cheat\"\nstatus=\"fully_supported\"\nmode=\"proton_runtime\"").unwrap();
        let community = DbEvidence { anticheat: Some(AntiCheat::EasyAntiCheat), status: SupportStatus::Unsupported, basis: Basis::Community, summary: "x".into() };
        let a = assess(&Inputs { detections: &d, manifest: Some(&m), db: std::slice::from_ref(&community), installed_steam_apps: &[] });
        assert_eq!((a[0].status, a[0].basis), (SupportStatus::FullySupported, Basis::DeveloperManifest));
        assert!(a[0].diagnostics.iter().any(|d| d.level == Level::Warning)); // runtime missing
        let verified = DbEvidence { anticheat: None, status: SupportStatus::PartiallySupported, basis: Basis::VerifiedTest, summary: "y".into() };
        let a = assess(&Inputs { detections: &d, manifest: Some(&m), db: &[community, verified], installed_steam_apps: &[1826330] });
        assert_eq!((a[0].status, a[0].basis), (SupportStatus::PartiallySupported, Basis::VerifiedTest));
        assert!(!a[0].diagnostics.iter().any(|d| d.level == Level::Warning));
    }
    #[test]
    fn manifest_only_anticheat_is_listed() {
        let m = manifest::parse("spec_version=1\n[[entries]]\nanticheat=\"battleye\"\nstatus=\"unsupported\"\nmode=\"blocked\"").unwrap();
        let a = assess(&Inputs { detections: &[], manifest: Some(&m), db: &[], installed_steam_apps: &[] });
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].status, SupportStatus::Unsupported);
    }
}
