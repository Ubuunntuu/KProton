//! Runtime discovery: Steam installations, library folders, installed games,
//! Proton builds (official + compatibilitytools.d) and system Wine.
//! Read-only: nothing here modifies Steam or game files.
pub mod vdf;
pub mod steam;
pub mod proton;
pub mod wine;
pub mod profile;
pub mod launch;
pub mod cache;
pub mod harness;
