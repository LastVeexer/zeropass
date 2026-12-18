//! Zip rilis ke `extract` milik updater (berjalan sebagai SYSTEM): tidak boleh
//! panic dan tidak boleh menulis di luar folder tujuan.
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let base = std::env::temp_dir().join(format!("zp-fuzz-extract-{}", std::process::id()));
    let dest = base.join("out");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&dest).expect("mkdir");
    let _ = zp_updater::extract(data, &dest);
    // Hanya folder `out` yang boleh ada di base.
    let names: Vec<_> =
        std::fs::read_dir(&base).expect("ls").filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
    assert_eq!(names, vec![std::ffi::OsString::from("out")], "file ditulis di luar folder tujuan");
    for e in std::fs::read_dir(&dest).expect("ls out").filter_map(|e| e.ok()) {
        assert!(e.file_type().expect("ft").is_file(), "extract hanya boleh menulis file biasa");
    }
});
