use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct OsRelease {
    pub id: String,
    pub id_like: Vec<String>,
    pub name: String,
    pub version_id: Option<String>,
    pub pretty_name: Option<String>,
    pub family: DistroFamily,
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DistroFamily { Fedora, Arch, Debian, Suse, #[default] Other }

/// Parse os-release(5): KEY=value, optional single/double quotes, `#` comments.
pub fn parse(s: &str) -> OsRelease {
    let mut m = HashMap::new();
    for line in s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            let v = v.strip_prefix('"').and_then(|x| x.strip_suffix('"'))
                .or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))
                .unwrap_or(v);
            m.insert(k.trim().to_string(), v.replace("\\\"", "\"").replace("\\\\", "\\"));
        }
    }
    let id = m.get("ID").cloned().unwrap_or_else(|| "linux".into());
    let id_like: Vec<String> = m.get("ID_LIKE").map(|s| s.split_whitespace().map(String::from).collect()).unwrap_or_default();
    let family = classify(&id, &id_like);
    OsRelease {
        name: m.get("NAME").cloned().unwrap_or_else(|| "Linux".into()),
        version_id: m.get("VERSION_ID").cloned(),
        pretty_name: m.get("PRETTY_NAME").cloned(),
        id, id_like, family,
    }
}

fn classify(id: &str, like: &[String]) -> DistroFamily {
    let all = std::iter::once(id).chain(like.iter().map(String::as_str));
    for i in all {
        match i {
            "fedora" | "nobara" | "rhel" | "centos" | "bazzite" => return DistroFamily::Fedora,
            "arch" | "cachyos" | "endeavouros" | "manjaro" | "steamos" => return DistroFamily::Arch,
            "debian" | "ubuntu" | "pop" | "linuxmint" => return DistroFamily::Debian,
            "suse" | "opensuse" | "opensuse-tumbleweed" => return DistroFamily::Suse,
            _ => {}
        }
    }
    DistroFamily::Other
}

pub fn detect() -> OsRelease {
    ["/etc/os-release", "/usr/lib/os-release"].iter()
        .find_map(|p| std::fs::read_to_string(p).ok())
        .map(|s| parse(&s)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nobara() {
        let r = parse("NAME=\"Nobara Linux\"\nVERSION=\"44\"\nID=nobara\nID_LIKE=\"rhel centos fedora\"\nVERSION_ID=44\n# c\n");
        assert_eq!(r.id, "nobara");
        assert_eq!(r.name, "Nobara Linux");
        assert_eq!(r.version_id.as_deref(), Some("44"));
        assert_eq!(r.family, DistroFamily::Fedora);
    }
    #[test]
    fn ubuntu_via_like() {
        let r = parse("ID=neon\nID_LIKE='ubuntu debian'\n");
        assert_eq!(r.family, DistroFamily::Debian);
    }
    #[test]
    fn empty() { assert_eq!(parse("").family, DistroFamily::Other); }
}
