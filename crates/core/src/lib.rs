//! KProton core: configuration, XDG paths, logging and shared error types.
pub mod config;
pub mod logging;
pub mod paths;

pub use config::{Config, ConfigError};
