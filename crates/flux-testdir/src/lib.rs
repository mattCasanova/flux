mod constants;

use std::path::{Path, PathBuf};

use crate::constants::PREFIX;

// No crate ships this one: it is only ever a `[dev-dependencies]`
// entry. A folder for one test's files, ported from the old Flux's
// test harness: made empty, and removed when it is dropped, so a test
// that fails leaves nothing behind.
#[derive(Debug)]
pub struct Scratch {
    folder: PathBuf,
}

impl Scratch {
    // `name` is the test's own: tests run at once, each in its own
    // folder. The process id keeps two test runs apart.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self::with_files(name, &[])
    }

    #[must_use]
    #[expect(
        clippy::panic,
        reason = "a test that cannot have its folder cannot go on, and only tests call this"
    )]
    pub fn with_files(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = std::env::temp_dir().join(format!("{PREFIX}-{name}-{}", std::process::id()));
        // What an earlier run left, had it been killed before its drop.
        if let Err(error) = std::fs::remove_dir_all(&folder)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            panic!("could not clear {}: {error}", folder.display());
        }
        if let Err(error) = std::fs::create_dir_all(&folder) {
            panic!("could not make {}: {error}", folder.display());
        }
        for (file, text) in files {
            if let Err(error) = std::fs::write(folder.join(file), text) {
                panic!("could not write {file} in {}: {error}", folder.display());
            }
        }
        Self { folder }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.folder
    }
}

impl Drop for Scratch {
    // Said and not a panic: a panic while a failed test unwinds would
    // hide the test's own failure.
    #[expect(
        clippy::print_stderr,
        reason = "a folder left behind is said where `cargo test` shows it"
    )]
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.folder) {
            eprintln!("could not remove {}: {error}", self.folder.display());
        }
    }
}
