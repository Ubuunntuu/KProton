use serde::Serialize;

/// Extract "620.70.06" from the NVRM line; works for both proprietary and open kernel modules.
pub fn parse_proc_version(s: &str) -> Option<String> {
    let line = s.lines().find(|l| l.starts_with("NVRM version:"))?;
    line.split_whitespace().find(|t| t.split('.').count() >= 2 && t.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))).map(String::from)
}

pub fn driver_version() -> Option<String> { parse_proc_version(&std::fs::read_to_string("/proc/driver/nvidia/version").ok()?) }

#[derive(Debug, Clone, Serialize)]
pub struct NvGpuSample {
    pub index: u32,
    pub name: String,
    pub gpu_util_percent: Option<u32>,
    pub mem_util_percent: Option<u32>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub temperature_c: Option<u32>,
    pub power_mw: Option<u32>,
}

/// Holds an NVML handle; create once and sample on demand (no background thread).
#[cfg(feature = "nvml")]
pub struct Nvml(nvml_wrapper::Nvml);

#[cfg(feature = "nvml")]
impl Nvml {
    pub fn init() -> Result<Self, String> { nvml_wrapper::Nvml::init().map(Self).map_err(|e| e.to_string()) }
    pub fn sample(&self) -> Vec<NvGpuSample> {
        use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
        let n = self.0.device_count().unwrap_or(0);
        (0..n).filter_map(|i| {
            let d = self.0.device_by_index(i).ok()?;
            let util = d.utilization_rates().ok();
            let mem = d.memory_info().ok();
            Some(NvGpuSample {
                index: i, name: d.name().unwrap_or_default(),
                gpu_util_percent: util.as_ref().map(|u| u.gpu), mem_util_percent: util.as_ref().map(|u| u.memory),
                vram_used_bytes: mem.as_ref().map(|m| m.used), vram_total_bytes: mem.as_ref().map(|m| m.total),
                temperature_c: d.temperature(TemperatureSensor::Gpu).ok(), power_mw: d.power_usage().ok(),
            })
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn proc_version() {
        let s = "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  620.70.06  Release Build  (root@x)  Thu\nGCC version: 16\n";
        assert_eq!(super::parse_proc_version(s).as_deref(), Some("620.70.06"));
        assert_eq!(super::parse_proc_version("NVRM version: NVIDIA UNIX x86_64 Kernel Module  550.54.14  Tue").as_deref(), Some("550.54.14"));
        assert!(super::parse_proc_version("").is_none());
    }
}
