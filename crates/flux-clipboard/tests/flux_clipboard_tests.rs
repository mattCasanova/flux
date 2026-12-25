// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flux_clipboard::{Clipboard, ClipboardError, Held, Kind};

// No test here reads the system's clipboard: what a read is made of
// is tested at the foot of `board.rs`, with a made-up board.

const SECRET: &str = "hunter2-and-a-path";

#[test]
fn what_is_held_is_printed_by_its_kind_and_never_with_what_it_is() {
    let held = [
        Held::Files(vec![PathBuf::from(SECRET), PathBuf::from("/two")]),
        Held::Text(SECRET.to_owned()),
        Held::Picture,
        Held::Nothing,
    ];
    let printed: Vec<String> = held.iter().map(|held| format!("{held:?}")).collect();
    assert_eq!(
        printed,
        ["Files(hidden)", "Text(hidden)", "Picture", "Nothing"]
    );
    for alternate in held.iter().map(|held| format!("{held:#?}")) {
        assert!(!alternate.contains(SECRET), "{alternate}");
        assert!(
            !alternate.chars().any(|c| c.is_ascii_digit()),
            "{alternate}"
        );
    }
}

#[test]
fn an_error_says_what_failed_in_its_own_words_and_keeps_its_cause() {
    let cause = || -> Box<dyn Error + Send + Sync> { Box::new(io::Error::other("the cause")) };
    let cases = [
        (
            ClipboardError::NotOpened(cause()),
            "the clipboard could not be opened",
        ),
        (
            ClipboardError::NotRead {
                kind: Kind::Files,
                cause: cause(),
            },
            "the clipboard's files could not be read",
        ),
        (
            ClipboardError::NotRead {
                kind: Kind::Text,
                cause: cause(),
            },
            "the clipboard's text could not be read",
        ),
        (
            ClipboardError::NotRead {
                kind: Kind::Picture,
                cause: cause(),
            },
            "the clipboard's picture could not be read",
        ),
        (
            ClipboardError::Refused(cause()),
            "nothing could be put on the clipboard",
        ),
    ];
    for (error, words) in cases {
        assert_eq!(error.to_string(), words);
        assert_eq!(
            error.source().map(ToString::to_string),
            Some("the cause".to_owned()),
            "{words}"
        );
    }
}

// Made, and not read: the system is asked nothing until the first
// read, so making one opens no clipboard.
#[test]
fn a_clipboard_is_made_without_asking_the_system_for_one() {
    assert_eq!(
        format!("{:?}", Clipboard::new()),
        "Clipboard { opened: false }"
    );
    assert_eq!(
        format!("{:?}", Clipboard::default()),
        "Clipboard { opened: false }"
    );
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn shipped_dependencies(manifest: &str) -> &str {
    let after = manifest
        .split("[dependencies]")
        .nth(1)
        .expect("a list of dependencies");
    after.split("\n[").next().expect("the list's own lines")
}

// A clipboard holds paths and text, which are the standard
// library's. So what reads one can be replaced alone.
#[test]
fn the_clipboard_names_none_of_fluxs_crates() {
    let dependencies = shipped_dependencies(include_str!("../Cargo.toml"));
    assert!(dependencies.contains("arboard"), "{dependencies}");
    assert!(
        !dependencies.contains("flux-"),
        "flux-clipboard must not depend on any of Flux's crates: {dependencies}"
    );
}

#[test]
fn only_the_clipboard_names_the_library_that_reads_one() {
    let manifests: Vec<PathBuf> = fs::read_dir(workspace().join("crates"))
        .expect("the crates")
        .map(|entry| entry.expect("an entry").path().join("Cargo.toml"))
        .collect();
    assert!(manifests.len() >= 32, "{manifests:?}");
    let naming: Vec<String> = manifests
        .iter()
        .filter(|manifest| {
            fs::read_to_string(manifest)
                .expect("a manifest")
                .contains("arboard")
        })
        .map(|manifest| manifest.display().to_string())
        .collect();
    assert_eq!(naming.len(), 1, "{naming:?}");
    assert!(
        naming[0].ends_with("flux-clipboard/Cargo.toml"),
        "{naming:?}"
    );
}

fn sources() -> Vec<PathBuf> {
    fs::read_dir(workspace().join("crates/flux-clipboard/src"))
        .expect("the crate's sources")
        .map(|entry| entry.expect("an entry").path())
        .collect()
}

// No type of the library is in what this crate makes public: no
// line that opens a public item, or a public field, names it.
#[test]
fn no_public_item_is_written_with_a_type_of_the_library() {
    let sources = sources();
    assert!(sources.len() >= 5, "{sources:?}");
    let mut named_somewhere = 0;
    for source in sources {
        let text = fs::read_to_string(&source).expect("a source file");
        named_somewhere += text.matches("arboard").count();
        for line in text.lines().filter(|line| {
            let line = line.trim_start();
            line.starts_with("pub ") && !line.starts_with("pub(crate)")
        }) {
            for library in ["arboard", "ImageData", "Error>", "Get<"] {
                assert!(
                    !line.contains(library) || line.contains("ClipboardError>"),
                    "{}: `{line}` names {library}",
                    source.display()
                );
            }
        }
    }
    assert!(
        named_somewhere >= 5,
        "the sources were read: {named_somewhere}"
    );
}
