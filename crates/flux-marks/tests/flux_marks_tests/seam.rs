use std::fs;
use std::path::{Path, PathBuf};

// The terminal reads marks with this. It takes bytes and gives
// values, and knows nothing of who sends the one or acts on the
// other.
#[test]
fn it_names_none_of_fluxs_crates() {
    let manifest = include_str!("../../Cargo.toml");
    let named: Vec<&str> = manifest
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with("flux-"))
        .collect();
    assert!(named.is_empty(), "{named:?}");
    let (_, listed) = manifest
        .split_once("[dependencies]")
        .expect("a list of dependencies");
    let (listed, _) = listed.split_once("[lints]").expect("the lints after it");
    assert_eq!(listed.trim(), "thiserror = { workspace = true }");
}

// Where a nonce comes from is its caller's: here nothing is random
// and nothing is read.
#[test]
fn it_reads_no_environment_file_clock_or_chance_and_logs_nothing() {
    let sources = sources_under(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    assert!(sources.len() >= 7, "{sources:?}");
    for path in sources {
        let source = fs::read_to_string(&path).expect("a source file");
        for banned in [
            "std::env",
            "std::fs",
            "std::thread",
            "Instant",
            "SystemTime",
            "RandomState",
            "log::",
        ] {
            assert!(!source.contains(banned), "{banned} in {}", path.display());
        }
    }
}

fn sources_under(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .expect("a folder of sources")
        .map(|entry| entry.expect("an entry").path())
        .flat_map(|path| {
            if path.is_dir() {
                sources_under(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}
