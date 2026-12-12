//! Linux system detection. Everything is read from procfs/sysfs/os-release —
//! no subprocesses, no privileges. Parsers take `&str` so they are unit-testable
//! against fixtures; the `detect*` functions do the file I/O.
pub mod os_release;
pub mod kernel;
pub mod hardware;
pub mod session;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SystemReport {
    pub os: os_release::OsRelease,
    pub kernel: kernel::KernelInfo,
    pub cpu: Option<hardware::CpuInfo>,
    pub memory: Option<hardware::MemInfo>,
    pub session: session::SessionInfo,
}

pub fn detect() -> SystemReport {
    SystemReport {
        os: os_release::detect(),
        kernel: kernel::detect(),
        cpu: hardware::detect_cpu(),
        memory: hardware::detect_mem(),
        session: session::detect(),
    }
}
