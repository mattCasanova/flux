// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

// What needs no PTY: the errors, and what the crate may name. The
// tests of a running shell are `tests/pty.rs`.

use std::error::Error as _;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use flux_color::Color;
use flux_math::{GridSize, PaneHeights, PixelSize, TerminalSize};
use flux_palette::Palette;
use flux_shell::{Launch, LineKeys};
use flux_shellsession::{ShellSession, StartError};
use flux_terminal::TerminalSetup;

const SIZE: TerminalSize = TerminalSize {
    grid: GridSize {
        columns: 80,
        rows: 24,
    },
    heights: PaneHeights::NONE,
    cell_pixels: PixelSize {
        width: 8,
        height: 17,
    },
};

// Neither shell here starts, so nothing asks what a color is.
const PALETTE: Palette = Palette::new(Color::WHITE, Color::BLACK);

fn manifest() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("the crate's manifest")
}

fn sources() -> Vec<(PathBuf, String)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    fs::read_dir(folder)
        .expect("the crate's sources")
        .map(|entry| entry.expect("a source file").path())
        .map(|path| {
            let text = fs::read_to_string(&path).expect("a source file's text");
            (path, text)
        })
        .collect()
}

// Up to its tests, which may name what the shipped code may not.
fn shipped(text: &str) -> &str {
    text.split("#[cfg(test)]").next().unwrap_or(text)
}

#[test]
fn a_shell_whose_folder_is_gone_does_not_start_and_the_error_says_why() {
    let gone = PathBuf::from("/no/such/folder/for/flux");
    let launch = Launch {
        program: PathBuf::from("/bin/sh"),
        arg0: None,
        arguments: Vec::new(),
        set: Vec::new(),
        unset: Vec::<OsString>::new(),
        folder: Some(gone),
        keys: LineKeys::of(Path::new("/bin/sh")),
    };
    let error = ShellSession::start(&launch, SIZE, TerminalSetup::new(PALETTE), || {})
        .expect_err("no such folder");
    assert!(matches!(
        &error,
        StartError::NoFolder(folder) if folder == Path::new("/no/such/folder/for/flux")
    ));
    assert_eq!(
        error.to_string(),
        "\"/no/such/folder/for/flux\" is not a folder to start in"
    );
    assert!(error.source().is_none(), "it says it all itself");
}

// Whatever else stops a start stays behind the PTY's own error, with
// its cause: no PTY where none opens, else no such program.
#[test]
fn a_start_that_fails_for_any_other_reason_keeps_the_ptys_error_as_its_cause() {
    let launch = Launch {
        program: PathBuf::from("/no/such/program/for/flux"),
        arg0: None,
        arguments: Vec::new(),
        set: Vec::new(),
        unset: Vec::<OsString>::new(),
        folder: None,
        keys: LineKeys::of(Path::new("/no/such/program/for/flux")),
    };
    let error = ShellSession::start(&launch, SIZE, TerminalSetup::new(PALETTE), || {})
        .expect_err("no such program");
    assert!(matches!(&error, StartError::Pty(_)), "{error:?}");
    assert_eq!(error.to_string(), "the shell did not start");
    assert!(error.source().is_some());
}

#[test]
fn a_session_is_held_by_one_thread_and_may_be_handed_to_another() {
    fn sendable<T: Send>() {}
    sendable::<ShellSession>();
}

#[test]
fn the_session_names_neither_the_window_nor_the_engine() {
    let manifest = manifest();
    for crate_name in [
        "flux-window",
        "flux-engine",
        "flux-views",
        "flux-renderer",
        "winit",
        "wgpu",
    ] {
        assert!(!manifest.contains(crate_name), "it names {crate_name}");
    }
}

#[test]
fn the_session_names_the_pty_only_through_fluxs_own_crate() {
    let manifest = manifest();
    for library in ["rustix", "pty-process", "alacritty", "libc"] {
        assert!(!manifest.contains(library), "its manifest names {library}");
    }
    for (path, text) in sources() {
        for library in ["rustix", "pty_process", "alacritty_terminal", "libc::"] {
            assert!(
                !shipped(&text).contains(library),
                "{} names {library}",
                path.display()
            );
        }
    }
}

// One file reads a clock: the reader, to know how long a batch its
// program began has been open (`reader.rs`). A length of time is no
// clock, so `Duration` may be named anywhere.
#[test]
fn only_the_reader_reads_a_clock_and_no_thread_sleeps() {
    for (path, text) in sources() {
        let is_the_reader = path.ends_with("reader.rs");
        for clock in ["Instant", "SystemTime", "sleep", "park_timeout"] {
            let named = shipped(&text).contains(clock);
            assert!(
                !named || (is_the_reader && clock == "Instant"),
                "{} names {clock}",
                path.display()
            );
        }
    }
}

// The lock is the crate's own: no guard of it is in what a public
// function gives, so nobody outside can hold the screen.
#[test]
fn nothing_public_gives_the_lock_or_a_guard_of_it() {
    for (path, text) in sources() {
        for line in shipped(&text).lines() {
            let public = line.trim_start().starts_with("pub ");
            for kept in ["MutexGuard", "FairLock", "Poisoned"] {
                assert!(
                    !(public && line.contains(kept)),
                    "{}: {line}",
                    path.display()
                );
            }
        }
    }
}

#[test]
fn the_session_has_no_unsafe() {
    for (path, text) in sources() {
        assert!(!text.contains("unsafe"), "{}", path.display());
    }
}
