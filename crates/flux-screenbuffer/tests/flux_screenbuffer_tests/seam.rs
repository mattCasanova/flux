use std::fs;
use std::path::{Path, PathBuf};

// The screen is pure: bytes in, a screen out. A dependency added by
// mistake fails this before it fails a design.
#[test]
fn the_screen_names_no_window_gpu_view_engine_thread_or_clock_crate() {
    let manifest = include_str!("../../Cargo.toml");
    for banned in [
        "winit",
        "wgpu",
        "flux-renderer",
        "flux-window",
        "flux-drawlist",
        "flux-views",
        "flux-engine",
        "flux-mux",
        "flux-paneframe",
        "flux-terminal",
        "flux-pty",
        "flux-shellsession",
        "rustix",
        "pty-process",
    ] {
        assert!(
            !manifest.contains(banned),
            "flux-screenbuffer must not depend on {banned}: it is a screen, and knows nothing of what fills or shows it"
        );
    }
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files_under(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).expect("a folder to read") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            found.extend(files_under(&path, ending));
        } else if path.to_string_lossy().ends_with(ending) {
            found.push(path);
        } else {
            // A file of another kind is not one asked for.
        }
    }
    found
}

// The parser's `Timeout` is handed a `Duration`, which is a length
// of time and no clock.
#[test]
fn the_screen_reads_no_clock_file_or_environment_and_starts_no_thread() {
    let sources = files_under(&workspace().join("crates/flux-screenbuffer/src"), ".rs");
    assert!(sources.len() >= 10, "{sources:?}");
    for source in sources {
        let text = fs::read_to_string(&source).expect("a source file");
        for banned in [
            "Instant",
            "SystemTime",
            "std::thread",
            "std::fs",
            "std::env",
            "std::net",
            "std::process",
            "::tty",
            "event_loop",
            "StdSyncHandler",
        ] {
            assert!(
                !text.contains(banned),
                "{} names {banned}",
                source.display()
            );
        }
    }
}

// The terminal's core is Flux's own, and one crate names it. The
// library and the parser Flux had before are named by none.
#[test]
fn only_the_screen_names_the_terminal_core() {
    let crates = workspace().join("crates");
    let manifests = files_under(&crates, "Cargo.toml");
    assert!(manifests.len() >= 25, "{manifests:?}");
    let naming = |words: &[&str]| -> Vec<String> {
        let mut naming: Vec<String> = manifests
            .iter()
            .filter(|manifest| {
                let text = fs::read_to_string(manifest).expect("a manifest");
                words.iter().any(|word| text.contains(word))
            })
            .map(|manifest| manifest.display().to_string())
            .collect();
        naming.sort();
        naming
    };
    assert_eq!(naming(&["alacritty", "vte"]), Vec::<String>::new());
    let core = naming(&["flux-core-"]);
    assert_eq!(core.len(), 1, "{core:?}");
    assert!(
        core[0].ends_with("flux-screenbuffer/Cargo.toml"),
        "{core:?}"
    );
}

// The names a source file takes from the core, as it calls them: a
// name taken as another is the other.
fn taken_from_the_core(source: &str) -> Vec<String> {
    source
        .split(';')
        .filter(|item| item.trim_start().starts_with("use flux_core_"))
        .flat_map(|item| {
            item.split([',', '{', '}'])
                .filter_map(|piece| {
                    piece
                        .split(|character: char| !character.is_alphanumeric() && character != '_')
                        .rfind(|word| !word.is_empty())
                })
                .filter(|word| word.chars().next().is_some_and(char::is_uppercase))
                .map(str::to_owned)
                .collect::<Vec<String>>()
        })
        .collect()
}

// No type of the core is in what this crate makes public: no line
// that opens a public item names one its file imports.
#[test]
fn no_public_item_is_written_with_a_type_of_the_core() {
    let sources = files_under(&workspace().join("crates/flux-screenbuffer/src"), ".rs");
    let mut core_names = 0;
    for source in sources {
        let text = fs::read_to_string(&source).expect("a source file");
        let taken = taken_from_the_core(&text);
        core_names += taken.len();
        for line in text
            .lines()
            .filter(|line| line.trim_start().starts_with("pub "))
        {
            let words: Vec<&str> = line
                .split(|character: char| !character.is_alphanumeric() && character != '_')
                .collect();
            for name in &taken {
                assert!(
                    !words.contains(&name.as_str()) && !line.contains("flux_core_"),
                    "{}: `{line}` names the core's {name}",
                    source.display()
                );
            }
        }
    }
    assert!(core_names >= 10, "the imports were read: {core_names}");
}
