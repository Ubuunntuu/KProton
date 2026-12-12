//! KProton Anti-Cheat Bridge.
//!
//! * `detect`   — identifies anti-cheat products from a game's files (read-only).
//! * `manifest` — the developer integration manifest (`kproton-anticheat.toml`),
//!   a declarative way for game developers to state Linux support.
//! * `assess`   — combines detections, developer manifests, installed Steam
//!   runtimes and database evidence into a support status.
//!
//! This crate never modifies, disables, hides from or emulates any anti-cheat.
pub mod detect;
pub mod manifest;
pub mod assess;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AntiCheat {
    EasyAntiCheat,
    #[serde(rename = "battleye")]
    BattlEye,
    RiotVanguard,
    EaJavelin,
    NprotectGameGuard,
    Xigncode3,
    /// Valve Anti-Cheat. Not file-detectable; known only from manifest/database.
    Vac,
    /// Activision RICOCHET. Not file-detectable; known only from manifest/database.
    Ricochet,
}

impl AntiCheat {
    pub fn display(self) -> &'static str {
        match self {
            Self::EasyAntiCheat => "Easy Anti-Cheat", Self::BattlEye => "BattlEye", Self::RiotVanguard => "Riot Vanguard",
            Self::EaJavelin => "EA Javelin", Self::NprotectGameGuard => "nProtect GameGuard", Self::Xigncode3 => "XIGNCODE3",
            Self::Vac => "Valve Anti-Cheat", Self::Ricochet => "RICOCHET",
        }
    }
    /// Whether an official Proton/Linux mechanism exists that a developer can enable.
    pub fn has_official_proton_path(self) -> bool { matches!(self, Self::EasyAntiCheat | Self::BattlEye) }
    /// Steam app id of the official Proton runtime for this anti-cheat, if any.
    pub fn steam_runtime_appid(self) -> Option<u32> {
        match self { Self::EasyAntiCheat => Some(1826330), Self::BattlEye => Some(1161040), _ => None }
    }
}

/// The five-state support model. Ordering is from best to worst-known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SupportStatus {
    FullySupported,
    SupportedWithDeveloperConfiguration,
    PartiallySupported,
    Unsupported,
    Unknown,
}

impl SupportStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FullySupported => "fully_supported", Self::SupportedWithDeveloperConfiguration => "supported_with_developer_configuration",
            Self::PartiallySupported => "partially_supported", Self::Unsupported => "unsupported", Self::Unknown => "unknown",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::FullySupported, Self::SupportedWithDeveloperConfiguration, Self::PartiallySupported, Self::Unsupported, Self::Unknown]
            .into_iter().find(|v| v.as_str() == s)
    }
}

/// Where a status claim comes from. Rendered to users so they can weigh it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// Reproducible test recorded in the local database.
    VerifiedTest,
    /// Declared by the developer via kproton-anticheat.toml.
    DeveloperManifest,
    /// Community report (unverified).
    Community,
    /// Inferred from the product's documented architecture, not tested per game.
    VendorArchitecture,
    /// No evidence.
    None,
}
