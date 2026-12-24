use std::fs;
use std::path::Path;

#[test]
fn it_names_no_other_crate_at_all() {
    let manifest = include_str!("../../Cargo.toml");
    assert!(!manifest.contains("dependencies]"));
}

// It is handed bytes and times, and says nothing of either.
#[test]
fn it_reads_no_disk_or_clock_and_has_no_lock() {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in fs::read_dir(sources).expect("a folder of sources") {
        let path = file.expect("an entry").path();
        let source = fs::read_to_string(&path).expect("a source file");
        for banned in [
            "std::env",
            "std::fs",
            "std::thread",
            "std::sync",
            "Instant",
            "SystemTime",
        ] {
            assert!(!source.contains(banned), "{banned} in {}", path.display());
        }
    }
}
