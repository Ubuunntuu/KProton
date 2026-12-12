//! Structured logging via `tracing`. Human-readable to stderr by default,
//! JSON lines when `json` is set (for diagnostic export / machine parsing).
use tracing_subscriber::{EnvFilter, fmt};

pub fn init(level: &str, json: bool) {
    let filter = EnvFilter::try_from_env("KPROTON_LOG").unwrap_or_else(|_| EnvFilter::new(level));
    let b = fmt().with_env_filter(filter).with_writer(std::io::stderr);
    // try_init: harmless if a subscriber is already installed (tests).
    let _ = if json { b.json().try_init() } else { b.try_init() };
}
