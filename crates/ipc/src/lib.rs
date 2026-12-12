//! KProton IPC protocol.
//!
//! Transport: Unix domain socket at `$XDG_RUNTIME_DIR/kproton/kprotond.sock`
//! (dir 0700, socket 0600). The daemon additionally verifies the peer UID via
//! SO_PEERCRED and rejects other users. Framing: one JSON object per line,
//! max `MAX_FRAME` bytes. Every request carries `v` (protocol version).
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
pub const MAX_FRAME: usize = 1 << 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum Request {
    Ping,
    SystemReport,
    GraphicsReport,
    Runtimes,
    Games,
    /// One-shot live sample (CPU/RAM/NVIDIA). Clients poll only while visible.
    PerfSample,
    /// All stored profiles (+ files that failed validation).
    Profiles,
    /// Stored profile, or a default one for an installed Steam game.
    GetProfile { id: String },
    SaveProfile { profile: kproton_runtime::profile::Profile },
    DeleteProfile { id: String },
    /// Dry run: what would be executed. No side effects.
    PlanLaunch { id: String },
    /// Execute the launch plan. Clients must only send this on explicit user action.
    Launch { id: String },
    ShaderCaches,
    /// Anti-cheat detection + assessment for one installed Steam game.
    AntiCheat { appid: u32 },
    /// Same, for every installed game.
    AntiCheatAll,
    CompatReports { appid: u32 },
    /// Add a community report. Environment fields are filled in by the daemon if absent.
    AddReport { report: kproton_compatdb::NewReport },
    /// Static analysis of one PE file (never executed).
    AnalyzeDriver { path: std::path::PathBuf },
    /// Summarise every .sys under a directory.
    ScanDrivers { dir: std::path::PathBuf },
    KernelCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Envelope<T> { pub v: u32, pub id: u64, #[serde(flatten)] pub body: T }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Response {
    Ok { result: serde_json::Value },
    Error { code: ErrorCode, message: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode { BadRequest, UnsupportedVersion, FrameTooLarge, Internal }

pub mod handlers;

/// Decode one request line; returns an error response (with id 0 if unknown).
pub fn decode_request(line: &str) -> Result<Envelope<Request>, Envelope<Response>> {
    let err = |id, code, m: String| Envelope { v: PROTOCOL_VERSION, id, body: Response::Error { code, message: m } };
    if line.len() > MAX_FRAME { return Err(err(0, ErrorCode::FrameTooLarge, "frame too large".into())); }
    let raw: serde_json::Value = serde_json::from_str(line).map_err(|e| err(0, ErrorCode::BadRequest, e.to_string()))?;
    let id = raw.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
    match raw.get("v").and_then(|v| v.as_u64()) {
        Some(v) if v == PROTOCOL_VERSION as u64 => {}
        _ => return Err(err(id, ErrorCode::UnsupportedVersion, format!("expected v={PROTOCOL_VERSION}"))),
    }
    serde_json::from_value(raw).map_err(|e| err(id, ErrorCode::BadRequest, e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decode_ok() {
        let e = decode_request(r#"{"v":1,"id":7,"method":"ping"}"#).unwrap();
        assert_eq!(e.id, 7); assert_eq!(e.body, Request::Ping);
    }
    #[test]
    fn decode_errors() {
        let code = |s: &str| match decode_request(s).unwrap_err().body { Response::Error { code, .. } => code, _ => unreachable!() };
        assert_eq!(code("not json"), ErrorCode::BadRequest);
        assert_eq!(code(r#"{"v":2,"id":1,"method":"ping"}"#), ErrorCode::UnsupportedVersion);
        assert_eq!(code(r#"{"v":1,"id":1,"method":"rm_rf"}"#), ErrorCode::BadRequest);
        assert_eq!(code(&"x".repeat(MAX_FRAME + 1)), ErrorCode::FrameTooLarge);
    }
    #[test]
    fn params() {
        let e = decode_request(r#"{"v":1,"id":2,"method":"get_profile","params":{"id":"steam-730"}}"#).unwrap();
        assert_eq!(e.body, Request::GetProfile { id: "steam-730".into() });
        assert!(decode_request(r#"{"v":1,"id":2,"method":"get_profile"}"#).is_err());
    }
    #[test]
    fn roundtrip_request() {
        let e = Envelope { v: 1, id: 3, body: Request::Games };
        let s = serde_json::to_string(&e).unwrap();
        assert_eq!(decode_request(&s).unwrap(), e);
    }
}
