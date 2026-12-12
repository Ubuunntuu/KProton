//! Locating PE drivers and Wine's kernel-side builtins.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Wine/Proton directories that contain Wine's own 64-bit PE builtins.
pub fn find_wine_driver_dirs() -> Vec<PathBuf> {
    let mut c: Vec<PathBuf> = ["/usr/lib64/wine/x86_64-windows", "/usr/lib/wine/x86_64-windows", "/usr/lib/x86_64-linux-gnu/wine/x86_64-windows",
        "/opt/wine-staging/lib64/wine/x86_64-windows", "/opt/wine-stable/lib64/wine/x86_64-windows"].iter().map(PathBuf::from).collect();
    if let Some(h) = std::env::var_os("HOME")
        && let Ok(rd) = std::fs::read_dir(PathBuf::from(h).join(".local/share/Steam/compatibilitytools.d")) {
            c.extend(rd.flatten().map(|e| e.path().join("files/lib/wine/x86_64-windows")));
        }
    c.into_iter().filter(|p| p.join("ntoskrnl.exe").is_file()).collect()
}

/// Exports of Wine's kernel-side builtins in `dir`: ntoskrnl.exe, hal.dll and
/// every `.sys` (drivers import from each other, e.g. hidclass.sys -> hidparse.sys).
pub fn wine_kernel_exports(dir: &Path) -> Option<BTreeSet<String>> {
    let mut set = BTreeSet::new();
    let mut files = vec![dir.join("ntoskrnl.exe"), dir.join("hal.dll")];
    files.extend(find_sys_files(dir, 1000));
    for f in files {
        if let Ok(a) = crate::pe::analyze_file(&f) { set.extend(a.exports); }
    }
    (!set.is_empty()).then_some(set)
}

/// Find `.sys` files under `root` (bounded depth/count, no symlink traversal).
pub fn find_sys_files(root: &Path, max: usize) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let p = e.path();
            if t.is_dir() && depth < 8 { stack.push((p, depth + 1)); }
            else if t.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("sys")) {
                out.push(p);
                if out.len() >= max { return out; }
            }
        }
    }
    out.sort();
    out
}
