//! No program is made in Flux's own process.
//!
//! A test that writes a file, gives it an execute bit and runs it
//! races every other test's child: one started while the file is open
//! for writing keeps it open until that child starts its own program,
//! and Linux will not run a file open for writing ("Text file busy").
//! So a test writes a program from a child that has ended
//! (`write_program` in `flux-app/src/changes/tests/repo.rs`), and no
//! code of Flux's, shipped or test, sets an execute bit itself, but on
//! the lines named here.

use crate::known::{self, Found, Known, line};
use crate::scan::is_word;
use crate::source::SourceFile;

/// The calls that set a mode. One with nothing between its brackets
/// reads the mode instead (`permissions.mode()`).
const SETTERS: [&str; 4] = ["from_mode(", "set_mode(", ".mode(", "::mode("];

/// The lines that set an execute bit on something nothing runs.
const OPEN: [Known; 2] = [
    line(
        "crates/flux-app/src/changes/tests/diff_real.rs",
        "set_mode(&mut permissions, 0o755)",
        "git reads the mode for its diff; nothing runs the file",
    ),
    line(
        "crates/flux-app/src/app/menu_detail.rs",
        "from_mode(0o755)",
        "a folder's mode, shown on its card; a folder is not run",
    ),
];

/// A whole number as Rust reads one: `0o755`, `0x1ed`, `0b1`, `493`,
/// with or without `_`.
fn number(word: &str) -> Option<u32> {
    let digits = word.replace('_', "");
    let (radix, rest) = match digits.get(..2) {
        Some("0o") => (8, digits.get(2..)),
        Some("0x") => (16, digits.get(2..)),
        Some("0b") => (2, digits.get(2..)),
        _ => (10, Some(digits.as_str())),
    };
    u32::from_str_radix(rest?, radix).ok()
}

/// Whether a mode set with `args`, the code between the call's
/// brackets, may make a program: a number there has an execute bit,
/// or there is none this can read (a name, `0o755u32`).
fn may_make_a_program(args: &str) -> bool {
    let numbers: Vec<Option<u32>> = args
        .split(|c: char| !is_word(c))
        .filter(|word| word.starts_with(|c: char| c.is_ascii_digit()))
        .map(number)
        .collect();
    numbers.is_empty()
        || numbers
            .iter()
            .any(|mode| mode.is_none_or(|mode| mode & 0o111 != 0))
}

/// Every call in the file, shipped or test, that sets a mode that may
/// make a program. A call whose brackets do not close is one.
fn programs_made(file: &SourceFile) -> Vec<Found> {
    let squeezed = &file.squeezed;
    let mut found: Vec<usize> = SETTERS
        .iter()
        .flat_map(|call| {
            known::places(squeezed.text(), call)
                .into_iter()
                .map(move |at| (at, at + call.len() - 1))
        })
        .filter(|(_, open)| {
            squeezed.closing(*open).is_none_or(|close| {
                let args = squeezed.slice(open + 1..close);
                !args.is_empty() && may_make_a_program(args)
            })
        })
        .map(|(at, _)| at)
        .collect();
    found.sort_unstable();
    found
        .into_iter()
        .map(|at| Found::at(file, at, "an execute bit is set"))
        .collect()
}

/// Rule 5. No code of Flux's makes a program in its own process: a
/// test writes one with `write_program`, from a child.
#[test]
fn no_program_is_made_in_flux_s_own_process() {
    let found: Vec<Found> = known::flux_files().flat_map(programs_made).collect();
    let faults = known::faults(&found, &OPEN);
    assert!(
        faults.is_empty(),
        "a file is given an execute bit in Flux's own process; write a program from a child \
         (`write_program` in `flux-app/src/changes/tests/repo.rs`), or name the line in \
         `doors/programs.rs` if nothing runs it:\n{}",
        faults.join("\n")
    );
}

/// The rule on made-up code: each way of setting a mode is found when
/// the mode may make a program, and not when it cannot or is read.
#[test]
fn a_mode_that_may_make_a_program_is_found() {
    let found = |text: &str| {
        let file = SourceFile::of("crates/flux-mux/src/state.rs", text);
        programs_made(&file).len()
    };
    let made = [
        "fn a() { std::fs::set_permissions(p, Permissions::from_mode(0o755)); }\n",
        "fn a() { PermissionsExt::set_mode(&mut permissions, 0o700); }\n",
        "fn a() { permissions.set_mode(0o100_711); }\n",
        "fn a() { File::options().write(true).mode(0o775).open(p); }\n",
        "fn a() { OpenOptionsExt::mode(&mut options, 493); }\n",
        "fn a() { Permissions::from_mode(0x1ed); }\n",
        "fn a(mode: u32) { Permissions::from_mode(mode); }\n",
        "fn a() { Permissions::from_mode(0o755u32); }\n",
        "#[cfg(test)]\nmod tests {\n    fn a() { Permissions::from_mode(0o755); }\n}\n",
    ];
    for text in made {
        assert_eq!(found(text), 1, "{text}");
    }
    let not_made = [
        "fn a() { Permissions::from_mode(0o644); }\n",
        "fn a() { options.mode(0o600); }\n",
        "fn a() { permissions.set_mode(0o000); }\n",
        "fn a() { let mode = meta.permissions().mode() & 0o777; }\n",
        "fn a() { self.term.mode().contains(TermMode::ALT_SCREEN); }\n",
        "fn a() { b(\"from_mode(0o755)\"); } // set_mode(0o755)\n",
    ];
    for text in not_made {
        assert_eq!(found(text), 0, "{text}");
    }
}
