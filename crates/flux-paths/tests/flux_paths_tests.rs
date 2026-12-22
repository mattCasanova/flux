// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::error::Error;

use flux_paths::NoFolder;

#[test]
fn no_folder_says_which_and_what_would_name_one() {
    let error = NoFolder {
        holds: "state",
        variable: "XDG_STATE_HOME",
    };
    assert_eq!(
        error.to_string(),
        "no state folder: neither XDG_STATE_HOME nor HOME names one"
    );
    assert!(error.source().is_none());
}
