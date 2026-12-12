//! Integration test over real PE kernel drivers shipped by Wine/Proton on this
//! machine. Skips (passes) when no Wine installation is present.
use kproton_kernel_research::{ntmap, pe, scan};

#[test]
fn analyses_all_wine_builtin_drivers() {
    let dirs = scan::find_wine_driver_dirs();
    if dirs.is_empty() { eprintln!("no Wine install found; skipping"); return; }
    for dir in dirs {
        let exports = scan::wine_kernel_exports(&dir).expect("ntoskrnl exports");
        assert!(exports.contains("IoCreateDevice"), "Wine ntoskrnl should export IoCreateDevice");
        let files = scan::find_sys_files(&dir, 500);
        assert!(!files.is_empty());
        let mut kernel = 0;
        for f in &files {
            let a = pe::analyze_file(f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            assert!(a.is_64, "{} should be PE32+", f.display());
            assert_eq!(a.origin, pe::Origin::WineBuiltin, "{}", f.display());
            if a.kind == pe::ImageKind::KernelDriver {
                kernel += 1;
                assert!(!a.driver_models.is_empty());
                let r = ntmap::research(&a.imports, Some(&exports));
                // Wine's own drivers link only against Wine's kernel: full coverage expected.
                assert_eq!(r.exported_by_wine_total, Some(r.kernel_import_total), "{}", f.display());
            }
        }
        eprintln!("{}: {} files, {} kernel drivers", dir.display(), files.len(), kernel);
        assert!(kernel > 0);
    }
}
