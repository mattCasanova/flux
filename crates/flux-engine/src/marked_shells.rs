use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use flux_file::{KeepError, keep_private};
use flux_marks::{NONCE_BYTES, Nonce};
use flux_shell::{
    Known, Launch, LaunchError, Marks, ScriptFile, Scripts, WrittenScripts, launch, sends_marks,
};
use flux_terminal::TerminalSetup;

use crate::constants::RANDOM_SOURCE;

// What a shell's marks need of the system, met at a trait so that a
// test hands in a nonce it knows and a disk that will not be written.
pub(crate) trait Supplies: fmt::Debug {
    // The file is there, as it is to be, once this is done. It is
    // asked for each file before each shell starts.
    fn keep(&self, under: &Path, file: &ScriptFile) -> Result<(), KeepError>;
    fn nonce(&self) -> io::Result<Nonce>;
}

#[derive(Clone, Copy, Debug)]
struct SystemSupplies;

impl Supplies for SystemSupplies {
    fn keep(&self, under: &Path, file: &ScriptFile) -> Result<(), KeepError> {
        keep_private(under, &file.path, file.contents)
    }

    fn nonce(&self) -> io::Result<Nonce> {
        let mut random = [0; NONCE_BYTES];
        File::open(RANDOM_SOURCE)?.read_exact(&mut random)?;
        Ok(Nonce::new(random))
    }
}

// What the shells that send marks are started with, held by whoever
// makes them. There is one only where Flux has a script for the shell
// every pane starts.
#[derive(Debug)]
pub struct MarkedShells {
    folder: PathBuf,
    scripts: Scripts,
    // As the person has it, for zsh to have again.
    zdotdir: Option<OsString>,
    supplies: Box<dyn Supplies>,
}

impl MarkedShells {
    // None, with nothing written, for a shell Flux has no script for.
    //
    // The files are written here, before there is a window, so that
    // no frame waits on it. Where they cannot be, that is a warning
    // and no more: each shell's start tries again.
    #[must_use]
    pub fn of(program: &Path, folder: &Path, zdotdir: Option<OsString>) -> Option<Self> {
        Self::with(program, folder, zdotdir, Box::new(SystemSupplies))
    }

    pub(crate) fn with(
        program: &Path,
        folder: &Path,
        zdotdir: Option<OsString>,
        supplies: Box<dyn Supplies>,
    ) -> Option<Self> {
        if !sends_marks(program) {
            return None;
        }
        let shells = Self {
            folder: folder.to_path_buf(),
            scripts: Scripts::under(folder),
            zdotdir,
            supplies,
        };
        if let Err(error) = shells.keep_scripts() {
            log::warn!(
                "the files a shell marks its commands by are not written, and each shell's start will try again: {}",
                flux_log::chain(&error)
            );
        }
        Some(shells)
    }

    // For the one shell about to start, and none, with a warning,
    // where it cannot sign its marks: that one is plain.
    //
    // A zsh started by files that are gone reads none of the
    // person's own, so they are looked at again here, on the thread
    // that draws, and written again if they are not as they were.
    pub(crate) fn for_one_shell(&self) -> Option<SignedStart<'_>> {
        let scripts = self
            .keep_scripts()
            .inspect_err(|error| {
                log::warn!(
                    "a shell starts that will not say where its commands begin and end, as its files are not there: {}",
                    flux_log::chain(error)
                );
            })
            .ok()?;
        let nonce = self
            .supplies
            .nonce()
            .inspect_err(|error| {
                log::warn!(
                    "a shell starts that will not say where its commands begin and end, as {RANDOM_SOURCE} could not be read: {error}"
                );
            })
            .ok()?;
        Some(SignedStart {
            nonce,
            scripts,
            zdotdir: self.zdotdir.as_ref(),
        })
    }

    fn keep_scripts(&self) -> Result<WrittenScripts, KeepError> {
        self.scripts
            .clone()
            .write(|file| self.supplies.keep(&self.folder, file))
    }
}

// One shell's start, and its nonce. That is private to this file, and
// leaves it in one way: by `ready`, which puts it in what the shell is started with and
// in what its terminal is made with, both at once.
#[derive(Debug)]
pub(crate) struct SignedStart<'a> {
    nonce: Nonce,
    scripts: WrittenScripts,
    zdotdir: Option<&'a OsString>,
}

impl SignedStart<'_> {
    pub(crate) fn ready(
        &self,
        known: Known<'_>,
        setup: TerminalSetup,
    ) -> Result<(Launch, TerminalSetup), LaunchError> {
        let marks = Marks {
            nonce: self.nonce.as_text(),
            scripts: &self.scripts,
            zdotdir: self.zdotdir.map(OsString::as_os_str),
        };
        let launch = launch(Known {
            marks: Some(marks),
            ..known
        })?;
        Ok((launch, setup.with_nonce(self.nonce.clone())))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;
    use std::ffi::{OsStr, OsString};
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use flux_file::KeepError;
    use flux_marks::Nonce;
    use flux_shell::{Known, Launch, ScriptFile};
    use flux_terminal::TerminalSetup;
    use flux_testdir::Scratch;
    use flux_testlog::logged;
    use flux_testscene::default_theme;
    use log::Level;

    use super::{MarkedShells, Supplies, SystemSupplies};

    const ZSH: &str = "/bin/zsh";
    const FOLDER: &str = "/made/up/state/shell";

    // A disk and a random source that do as a test says. Its nonces
    // are of ones, then of twos.
    #[derive(Clone, Debug, Default)]
    pub(crate) struct MadeUp {
        full: Rc<Cell<bool>>,
        no_random: Rc<Cell<bool>>,
        nonces: Rc<Cell<u8>>,
    }

    impl Supplies for MadeUp {
        fn keep(&self, under: &Path, file: &ScriptFile) -> Result<(), KeepError> {
            if self.full.get() || !file.path.starts_with(under) {
                let full = io::Error::other("the disk is full");
                return Err(KeepError::Unwritten(PathBuf::from("/a/script"), full));
            }
            Ok(())
        }

        fn nonce(&self) -> io::Result<Nonce> {
            if self.no_random.get() {
                return Err(io::Error::other("no such source"));
            }
            self.nonces.set(self.nonces.get() + 1);
            Ok(Nonce::new([self.nonces.get(); 16]))
        }
    }

    fn known(program: &str) -> Known<'_> {
        Known {
            program: Path::new(program),
            login: true,
            folder: None,
            term: "xterm-256color",
            colorterm: "truecolor",
            term_program: "Flux",
            term_program_version: "1.2.3",
            marks: None,
        }
    }

    fn setup() -> TerminalSetup {
        TerminalSetup::new(default_theme().palette())
    }

    fn marks(supplies: &MadeUp) -> MarkedShells {
        let theirs = Some(OsString::from("/their/zdotdir"));
        MarkedShells::with(
            Path::new(ZSH),
            Path::new(FOLDER),
            theirs,
            Box::new(supplies.clone()),
        )
        .expect("zsh has a script")
    }

    fn value_of<'a>(launch: &'a Launch, wanted: &str) -> Option<&'a OsStr> {
        launch
            .set
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.as_os_str())
    }

    #[test]
    fn a_zsh_is_asked_for_marks_with_its_nonce_the_scripts_folder_and_the_persons_zdotdir() {
        let marks = marks(&MadeUp::default());
        let one = marks.for_one_shell().expect("it can sign");
        let (launch, its_setup) = one.ready(known("/bin/zsh"), setup()).expect("a launch");
        let nonce = Nonce::new([1; 16]);
        assert_eq!(
            value_of(&launch, "FLUX_NONCE"),
            Some(OsStr::new(nonce.as_text()))
        );
        assert_eq!(its_setup, setup().with_nonce(nonce));
        let folder = value_of(&launch, "ZDOTDIR").expect("the scripts' folder");
        assert!(
            Path::new(folder).starts_with(FOLDER),
            "{}",
            folder.display()
        );
        assert_eq!(
            value_of(&launch, "FLUX_ZDOTDIR"),
            Some(OsStr::new("/their/zdotdir"))
        );
    }

    #[test]
    fn for_a_shell_with_no_script_nothing_is_written_and_nothing_said() {
        let full = MadeUp::default();
        full.full.set(true);
        for program in ["/bin/dash", "/bin/sh"] {
            let (none, lines) = logged(|| {
                let supplies = Box::new(full.clone());
                MarkedShells::with(Path::new(program), Path::new(FOLDER), None, supplies).is_none()
            });
            assert!(none, "{program}");
            assert_eq!(lines, []);
        }
    }

    // A disk that was full at the start is tried again.
    #[test]
    fn files_that_cannot_be_written_at_the_start_are_a_warning_and_each_shell_tries_again() {
        let supplies = MadeUp::default();
        supplies.full.set(true);
        let (shells, lines) = logged(|| marks(&supplies));
        assert_eq!(
            lines,
            [(
                Level::Warn,
                "the files a shell marks its commands by are not written, and each shell's start will try again: /a/script could not be written: the disk is full"
                    .to_owned()
            )]
        );
        assert!(shells.for_one_shell().is_none(), "still full");
        supplies.full.set(false);
        assert!(shells.for_one_shell().is_some());
    }

    #[test]
    fn a_shell_whose_files_or_whose_nonce_cannot_be_had_is_plain_with_one_warning_and_the_next_is_not()
     {
        let supplies = MadeUp::default();
        let marks = marks(&supplies);
        for (fails, why) in [
            (
                &supplies.full,
                "its files are not there: /a/script could not be written: the disk is full",
            ),
            (
                &supplies.no_random,
                "/dev/urandom could not be read: no such source",
            ),
        ] {
            fails.set(true);
            let (one, lines) = logged(|| marks.for_one_shell().is_some());
            assert!(!one, "{why}");
            assert_eq!(
                lines,
                [(
                    Level::Warn,
                    format!(
                        "a shell starts that will not say where its commands begin and end, as {why}"
                    )
                )]
            );
            fails.set(false);
            assert!(marks.for_one_shell().is_some());
        }
    }

    #[test]
    fn a_nonce_is_printed_with_nothing_that_holds_it() {
        let marks = marks(&MadeUp::default());
        let one = marks.for_one_shell().expect("it can sign");
        let started = one.ready(known("/bin/zsh"), setup()).expect("a launch");
        let printed = format!("{one:?} {started:?} {started:#?} {marks:?}");
        assert!(printed.contains("Nonce(hidden)"));
        assert!(!printed.contains(Nonce::new([1; 16]).as_text()));
    }

    // The real disk, under a folder of the test's: written at the
    // start, and again for a shell where they have gone since.
    #[test]
    fn the_scripts_are_on_disk_at_the_start_and_again_for_a_shell_once_they_have_gone() {
        let state = Scratch::for_this_test(&[]);
        let folder = state.path().join("shell");
        let marks = MarkedShells::of(Path::new(ZSH), &folder, None).expect("zsh has a script");
        let all_there = || {
            marks
                .scripts
                .files()
                .iter()
                .all(|file| fs::read_to_string(&file.path).is_ok_and(|on| on == file.contents))
        };
        assert!(all_there());
        fs::remove_dir_all(&folder).expect("they are removed");
        assert!(!all_there());
        assert!(marks.for_one_shell().is_some());
        assert!(all_there());
    }

    #[test]
    fn the_system_gives_another_nonce_each_time() {
        let nonce = || SystemSupplies.nonce().expect("a random source");
        assert_ne!(nonce(), nonce());
    }
}
