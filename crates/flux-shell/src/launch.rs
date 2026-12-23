use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::constants::{COLORTERM, LOGIN_MARK, TAKEN_OUT, TERM};
use crate::error::LaunchError;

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
}

// What to start, as plain values: whoever opens the PTY is handed
// this and knows nothing of shells.
#[derive(Clone, Debug, PartialEq, Eq)]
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
}

// No shell needs an argument to be a login shell or to read from
// its terminal, so none is passed.
pub fn launch(known: Known<'_>) -> Result<Launch, LaunchError> {
    let arg0 = if known.login {
        Some(login_name(known.program)?)
    } else {
        None
    };
    Ok(Launch {
        program: known.program.to_path_buf(),
        arg0,
        arguments: Vec::new(),
        set: vec![
            (TERM.into(), known.term.into()),
            (COLORTERM.into(), known.colorterm.into()),
        ],
        unset: TAKEN_OUT.map(OsString::from).to_vec(),
        folder: known.folder.map(Path::to_path_buf),
    })
}

fn login_name(program: &Path) -> Result<OsString, LaunchError> {
    let name = program
        .file_name()
        .ok_or_else(|| LaunchError::NoName(program.to_path_buf()))?;
    let mut marked = OsString::from(LOGIN_MARK);
    marked.push(name);
    Ok(marked)
}
