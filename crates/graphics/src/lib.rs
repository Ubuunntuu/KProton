//! GPU / graphics stack detection.
//! - GPUs enumerated from sysfs DRM nodes (vendor-agnostic, no privileges).
//! - NVIDIA driver version from /proc/driver/nvidia/version.
//! - Vulkan ICD manifests read from the loader search paths (this tells us which
//!   drivers are *installed*; it does not prove a device works — `vulkaninfo`
//!   probing is a separate, explicit diagnostic).
//! - Live NVIDIA metrics via NVML (dlopened at runtime; absent => None).
pub mod drm;
pub mod vulkan;
pub mod nvidia;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct GraphicsReport {
    pub gpus: Vec<drm::Gpu>,
    pub nvidia_driver: Option<String>,
    pub vulkan_icds: Vec<vulkan::IcdManifest>,
}

pub fn detect() -> GraphicsReport {
    GraphicsReport { gpus: drm::enumerate(), nvidia_driver: nvidia::driver_version(), vulkan_icds: vulkan::installed_icds() }
}
