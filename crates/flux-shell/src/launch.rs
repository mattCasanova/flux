use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};

use crate::bash;
use crate::constants::{
    COLORTERM, HIDDEN, LOGIN_MARK, NONCE, PWD, SHELL, TAKEN_OUT, TERM, TERM_PROGRAM,
    TERM_PROGRAM_VERSION,
};
use crate::error::LaunchError;
use crate::fish;
use crate::kind::Kind;
use crate::line_keys::LineKeys;
use crate::scripts::WrittenScripts;
use crate::zsh;

// What is known when a pane's shell is to start. Nothing here is
// read by this crate: whoever asks reads the environment and the
// settings, and hands the values over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known<'a> {
    // The shell's program, as the system or `SHELL` names it.
    pub program: &'a Path,
    // A login shell reads its login files (`.zprofile`,
    // `.bash_profile`): on a Mac that is where the search path is
    // set up, and the system's own terminals start every shell as
    // one.
    pub login: bool,
    // None leaves the shell where Flux itself is.
    pub folder: Option<&'a Path>,
    // What the terminal says it is, and how many colors it draws:
    // the screen's to know, so they are handed in.
    pub term: &'a str,
    pub colorterm: &'a str,
    // The terminal's name and its version, for a program that asks
    // which terminal it is in. They take the place of those of
    // whatever terminal Flux itself was started from.
    pub term_program: &'a str,
    pub term_program_version: &'a str,
    // None starts any shell as a plain one. A shell Flux has no
    // script for is started so all the same.
    pub marks: Option<Marks<'a>>,
}

// What a shell needs to say where each command begins and ends.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Marks<'a> {
    // The secret this one shell signs its marks with, as it is to
    // write it.
    pub nonce: &'a str,
    // Had only by writing them: a zsh whose files are not there reads
    // none of the person's own either.
    pub scripts: &'a WrittenScripts,
    // zsh's `ZDOTDIR` as the person has it set, if they have.
    pub zdotdir: Option<&'a OsStr>,
}

// The nonce is in no log.
impl Debug for Marks<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Marks")
            .field("nonce", &HIDDEN)
            .field("scripts", &self.scripts)
            .field("zdotdir", &self.zdotdir)
            .finish()
    }
}

// What to start, as plain values: whoever opens the PTY is handed
// this and knows nothing of shells.
#[derive(Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    // The name the program is started under, where that is not its
    // path.
    pub arg0: Option<OsString>,
    pub arguments: Vec<OsString>,
    // Set in the program's environment, and taken out of it. The
    // rest is Flux's own, handed on as it is: the person's locale
    // among it, which the old Flux wrote over.
    pub set: Vec<(OsString, OsString)>,
    pub unset: Vec<OsString>,
    pub folder: Option<PathBuf>,
    // The two keys the shell started so takes, for whoever sends it a
    // line.
    pub keys: LineKeys,
}

// Every field but the nonce's value, which is among what is set.
impl Debug for Launch {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            program,
            arg0,
            arguments,
            set,
            unset,
            folder,
            keys,
        } = self;
        let set: Vec<(&OsStr, &OsStr)> = set
            .iter()
            .map(|(name, value)| {
                let shown = if name == NONCE {
                    OsStr::new(HIDDEN)
                } else {
                    value.as_os_str()
                };
                (name.as_os_str(), shown)
            })
            .collect();
        f.debug_struct("Launch")
            .field("program", program)
            .field("arg0", arg0)
            .field("arguments", arguments)
            .field("set", &set)
            .field("unset", unset)
            .field("folder", folder)
            .field("keys", keys)
            .finish()
    }
}

// No shell needs an argument to be a login shell or to read from
// its terminal, so none is passed.
pub fn launch(known: Known<'_>) -> Result<Launch, LaunchError> {
    let arg0 = if known.login {
        Some(login_name(known.program)?)
    } else {
        None
    };
    let kind = Kind::of(known.program);
    let mut set = vec![
        (TERM.into(), known.term.into()),
        (COLORTERM.into(), known.colorterm.into()),
        (TERM_PROGRAM.into(), known.term_program.into()),
        (
            TERM_PROGRAM_VERSION.into(),
            known.term_program_version.into(),
        ),
        (SHELL.into(), known.program.into()),
    ];
    if let Some(folder) = known.folder {
        set.push((PWD.into(), folder.into()));
    }
    let plain = Launch {
        program: known.program.to_path_buf(),
        arg0,
        arguments: Vec::new(),
        set,
        unset: TAKEN_OUT.map(OsString::from).to_vec(),
        folder: known.folder.map(Path::to_path_buf),
        keys: LineKeys::of_kind(kind),
    };
    Ok(match (kind, known.marks) {
        (Kind::Zsh, Some(marks)) => zsh::with_marks(signing(plain, marks.nonce), marks),
        (Kind::Fish, Some(marks)) => fish::with_marks(signing(plain, marks.nonce), marks),
        (Kind::Bash, Some(marks)) => bash::with_marks(signing(plain, marks.nonce), marks),
        (Kind::Zsh | Kind::Fish | Kind::Bash, None) | (Kind::Plain, _) => plain,
    })
}

// By one name for every shell, so `Debug` hides it for each.
fn signing(mut launch: Launch, nonce: &str) -> Launch {
    launch.set.push((NONCE.into(), nonce.into()));
    launch
}

fn login_name(program: &Path) -> Result<OsString, LaunchError> {
    let name = program
        .file_name()
        .ok_or_else(|| LaunchError::NoName(program.to_path_buf()))?;
    let mut marked = OsString::from(LOGIN_MARK);
    marked.push(name);
    Ok(marked)
}
