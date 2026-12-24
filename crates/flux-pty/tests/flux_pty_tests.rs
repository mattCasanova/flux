// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::error::Error;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use flux_pty::{Pty, PtyReader, PtySize, PtyWriter, Start, StartError, start};
use flux_testdir::Scratch;

const SIZE: PtySize = PtySize {
    columns: 80,
    rows: 24,
    cell_width: 0,
    cell_height: 0,
};

// Said before a PTY is opened, so it is said in a sandbox too.
#[test]
fn a_folder_that_is_gone_is_an_error_naming_it_and_nothing_is_started() {
    is_refused_for(Path::new("/no/such/flux/folder"));
}

#[test]
fn a_folder_that_may_not_be_entered_is_refused_as_one_that_is_gone() {
    let test = Scratch::for_this_test(&[]);
    let shut = test.path().join("shut");
    fs::create_dir_all(&shut).expect("a folder");
    let let_in = |mode| {
        fs::set_permissions(&shut, fs::Permissions::from_mode(mode)).expect("its owner's to say");
    };
    let_in(0o600);
    let may_enter_all = shut.join(".").is_dir();
    if !may_enter_all {
        assert!(shut.is_dir(), "it is there to be seen");
        is_refused_for(&shut);
    }
    let_in(0o700);
}

fn is_refused_for(folder: &Path) {
    let refused = start(&Start {
        program: Path::new("/bin/sh"),
        arg0: None,
        arguments: &[],
        unset: &[],
        set: &[],
        folder: Some(folder),
        size: SIZE,
    });
    let Err(StartError::NoFolder(named)) = refused else {
        panic!("started, or refused for another reason: {refused:?}");
    };
    assert_eq!(named, folder);
}

#[test]
fn an_error_says_what_failed_in_its_own_words_and_keeps_its_cause() {
    let cause = || io::Error::other("the cause");
    let program = PathBuf::from("/bin/a\u{1b}shell");
    let cases = [
        (
            StartError::NoFolder(PathBuf::from("/gone")),
            "\"/gone\" is not a folder to start in",
            false,
        ),
        (StartError::NoPty(cause()), "no PTY could be opened", true),
        (
            StartError::NoSize(cause()),
            "the PTY did not take its size",
            true,
        ),
        (
            StartError::NoProgram(program.clone()),
            "there is no program \"/bin/a\\u{1b}shell\"",
            false,
        ),
        (
            StartError::NotStarted {
                program,
                cause: cause(),
            },
            "\"/bin/a\\u{1b}shell\" did not start",
            true,
        ),
    ];
    for (error, words, has_a_cause) in cases {
        assert_eq!(error.to_string(), words);
        assert_eq!(
            error.source().map(ToString::to_string),
            has_a_cause.then(|| "the cause".to_owned()),
            "{words}"
        );
    }
}

// The engine drops a PTY where it draws, a thread of the shell's
// own reads it, and another writes to it.
// A program reads the screen's pixels, which are the cells times one
// cell's: 0 either way is "not known", and so is a side past the 16
// bits the system keeps, where neither is told.
#[test]
fn a_size_says_whether_a_program_is_told_its_screens_pixels() {
    let with_cell = |cell_width, cell_height| PtySize {
        cell_width,
        cell_height,
        ..SIZE
    };
    assert!(with_cell(8, 17).tells_pixels());
    assert!(!SIZE.tells_pixels(), "a cell of no known size");
    assert!(!with_cell(8, 0).tells_pixels(), "one side not known");
    assert!(!with_cell(0, 17).tells_pixels(), "the other");
    assert!(with_cell(819, 2_730).tells_pixels(), "65,520 each way");
    assert!(!with_cell(820, 17).tells_pixels(), "65,600 across");
    assert!(!with_cell(8, 2_731).tells_pixels(), "65,544 down");
}

#[test]
fn each_of_the_three_a_start_gives_can_go_to_a_thread_of_its_own() {
    fn handed_over<T: Send + 'static>() {}
    handed_over::<Pty>();
    handed_over::<PtyReader>();
    handed_over::<PtyWriter>();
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

// A PTY needs no styled text and no size type: a size is four plain
// numbers. So what opens one can be read, and replaced, alone.
#[test]
fn the_pty_names_none_of_fluxs_crates() {
    let dependencies = shipped_dependencies(include_str!("../Cargo.toml"));
    assert!(dependencies.contains("pty-process"), "{dependencies}");
    assert!(
        !dependencies.contains("flux-"),
        "flux-pty must not depend on any of Flux's crates: {dependencies}"
    );
}

#[test]
fn only_the_pty_names_the_libraries_that_open_one() {
    let manifests: Vec<PathBuf> = fs::read_dir(workspace().join("crates"))
        .expect("the crates")
        .map(|entry| entry.expect("an entry").path().join("Cargo.toml"))
        .collect();
    assert!(manifests.len() >= 29, "{manifests:?}");
    let naming: Vec<String> = manifests
        .iter()
        .filter(|manifest| {
            let text = fs::read_to_string(manifest).expect("a manifest");
            text.contains("rustix") || text.contains("pty-process") || text.contains("pty_process")
        })
        .map(|manifest| manifest.display().to_string())
        .collect();
    assert_eq!(naming.len(), 1, "{naming:?}");
    assert!(naming[0].ends_with("flux-pty/Cargo.toml"), "{naming:?}");
}

fn sources() -> Vec<PathBuf> {
    fs::read_dir(workspace().join("crates/flux-pty/src"))
        .expect("the crate's sources")
        .map(|entry| entry.expect("an entry").path())
        .collect()
}

// No type of either library is in what this crate makes public: no
// line that opens a public item, or a public field, names one.
#[test]
fn no_public_item_is_written_with_a_type_of_either_library() {
    let sources = sources();
    assert!(sources.len() >= 8, "{sources:?}");
    let mut named_somewhere = 0;
    for source in sources {
        let text = fs::read_to_string(&source).expect("a source file");
        named_somewhere += text.matches("pty_process").count() + text.matches("rustix").count();
        for line in text.lines().filter(|line| {
            let line = line.trim_start();
            line.starts_with("pub ") && !line.starts_with("pub(crate)")
        }) {
            for library in ["pty_process", "rustix", "Master", "Errno", "Pid", "Signal"] {
                assert!(
                    !line.contains(library),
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

// Nothing here is Flux's own to mark unsafe: the library does what
// must be done between the fork and the exec.
#[test]
fn the_pty_has_no_unsafe_and_reads_no_clock() {
    for source in sources() {
        let text = fs::read_to_string(&source).expect("a source file");
        for banned in ["unsafe", "Instant", "SystemTime"] {
            assert!(
                !text.contains(banned),
                "{} names {banned}",
                source.display()
            );
        }
    }
}
