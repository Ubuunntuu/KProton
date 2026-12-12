use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CpuInfo { pub model: String, pub logical_cores: usize, pub vendor: Option<String> }

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub struct MemInfo { pub total_kib: u64, pub available_kib: u64, pub swap_total_kib: u64, pub swap_free_kib: u64 }

pub fn parse_cpuinfo(s: &str) -> Option<CpuInfo> {
    let field = |k: &str| s.lines().find_map(|l| { let (a, b) = l.split_once(':')?; (a.trim() == k).then(|| b.trim().to_string()) });
    let cores = s.lines().filter(|l| l.split(':').next().is_some_and(|k| k.trim() == "processor")).count();
    Some(CpuInfo { model: field("model name")?, logical_cores: cores, vendor: field("vendor_id") })
}

pub fn parse_meminfo(s: &str) -> Option<MemInfo> {
    let get = |k: &str| s.lines().find_map(|l| {
        let (a, b) = l.split_once(':')?;
        (a == k).then(|| b.split_whitespace().next()?.parse::<u64>().ok()).flatten()
    });
    Some(MemInfo { total_kib: get("MemTotal")?, available_kib: get("MemAvailable")?, swap_total_kib: get("SwapTotal").unwrap_or(0), swap_free_kib: get("SwapFree").unwrap_or(0) })
}

pub fn detect_cpu() -> Option<CpuInfo> { parse_cpuinfo(&std::fs::read_to_string("/proc/cpuinfo").ok()?) }
pub fn detect_mem() -> Option<MemInfo> { parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?) }

/// CPU utilisation from two /proc/stat samples (aggregate "cpu" line).
#[derive(Debug, Clone, Copy)]
pub struct CpuTimes { pub idle: u64, pub total: u64 }
pub fn parse_stat(s: &str) -> Option<CpuTimes> {
    let l = s.lines().find(|l| l.starts_with("cpu "))?;
    let v: Vec<u64> = l.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
    if v.len() < 4 { return None; }
    // idle + iowait count as idle; guest fields are already included in user/nice.
    let idle = v[3] + v.get(4).copied().unwrap_or(0);
    Some(CpuTimes { idle, total: v.iter().take(8).sum() })
}
pub fn read_cpu_times() -> Option<CpuTimes> { parse_stat(&std::fs::read_to_string("/proc/stat").ok()?) }
pub fn cpu_usage(a: CpuTimes, b: CpuTimes) -> Option<f64> {
    let dt = b.total.checked_sub(a.total)?; let di = b.idle.checked_sub(a.idle)?;
    (dt > 0).then(|| 100.0 * (dt.saturating_sub(di)) as f64 / dt as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu() {
        let s = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD Ryzen 7 5800X\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 7 5800X\n";
        let c = parse_cpuinfo(s).unwrap();
        assert_eq!(c.logical_cores, 2); assert_eq!(c.model, "AMD Ryzen 7 5800X");
    }
    #[test]
    fn mem() {
        let m = parse_meminfo("MemTotal:       32000000 kB\nMemFree: 1 kB\nMemAvailable:   16000000 kB\n").unwrap();
        assert_eq!(m.total_kib, 32_000_000); assert_eq!(m.available_kib, 16_000_000);
    }
    #[test]
    fn stat_usage() {
        let a = parse_stat("cpu  100 0 100 800 0 0 0 0 0 0\n").unwrap();
        let b = parse_stat("cpu  150 0 150 900 0 0 0 0 0 0\n").unwrap();
        assert!((cpu_usage(a, b).unwrap() - 50.0).abs() < 1e-9);
    }
}
