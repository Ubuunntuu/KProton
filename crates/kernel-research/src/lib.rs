//! KProton Kernel Research Engine.
//!
//! STATIC ANALYSIS ONLY. This crate reads Windows PE files and Linux kernel
//! configuration. It never loads, maps for execution, or runs a Windows driver,
//! and never loads Linux kernel modules. Experiments that execute anything are
//! confined to virtual machines (see documentation/kernel-research.md).
pub mod pe;
pub mod ntmap;
pub mod linux;
pub mod scan;
