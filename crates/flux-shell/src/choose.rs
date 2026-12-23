use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::constants::{FALLBACK_SHELL, LAST_SHELL, PATH_SEPARATOR};

// The shell to start in every pane, and why it is not the one
// `SHELL` names where it is not: whoever asked says so, once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub program: PathBuf,
    pub not_the_named: Option<NotNamed>,
}

// The value is kept as the environment held it, which need not be
// text, and shown as `{:?}` shows it: it is the person's own, and
// may hold anything.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum NotNamed {
    #[error("SHELL is not set")]
    Unset,
    #[error("SHELL is {0:?}, which is not there")]
    NotThere(OsString),
    #[error("SHELL is {0:?}, which is not on the search path")]
    NotOnTheSearchPath(OsString),
}

// The old Flux's rule. `named` is the value of `SHELL`, if it is
// set; `search` the folders of `PATH`, in their order; `there` says
// whether a program is a file on this machine. Nothing is read
// here.
//
// A value with a slash in it is the program's path. One with none is
// its name, looked for along `search` and then taken as the path it
// was found at. Unset, or naming what is not a file on this machine:
// `/bin/zsh` if that is there, else `/bin/sh`, which is not looked
// for (with neither, nothing can be started, and starting the pane
// says so).
pub fn choose<T>(named: Option<&OsStr>, search: &[PathBuf], there: T) -> Chosen
where
    T: Fn(&Path) -> bool,
{
    let Some(named) = named else {
        return fallback(NotNamed::Unset, &there);
    };
    let found = if named.as_encoded_bytes().contains(&PATH_SEPARATOR) {
        let program = PathBuf::from(named);
        there(&program)
            .then_some(program)
            .ok_or_else(|| NotNamed::NotThere(named.to_owned()))
    } else {
        on_the_search_path(named, search, &there)
            .ok_or_else(|| NotNamed::NotOnTheSearchPath(named.to_owned()))
    };
    match found {
        // A path with no last part (`/`, `..`) names no program.
        Ok(program) if program.file_name().is_some() => Chosen {
            program,
            not_the_named: None,
        },
        Ok(_) => fallback(NotNamed::NotThere(named.to_owned()), &there),
        Err(why) => fallback(why, &there),
    }
}

// A folder with no name stands for the folder Flux was started in,
// and is passed over: a shell is not taken from wherever that
// happens to be.
fn on_the_search_path<T>(name: &OsStr, search: &[PathBuf], there: &T) -> Option<PathBuf>
where
    T: Fn(&Path) -> bool,
{
    if name.is_empty() {
        return None;
    }
    search
        .iter()
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(|folder| folder.join(name))
        .find(|program| there(program))
}

fn fallback<T>(why: NotNamed, there: &T) -> Chosen
where
    T: Fn(&Path) -> bool,
{
    let usual = Path::new(FALLBACK_SHELL);
    let program = if there(usual) {
        usual
    } else {
        Path::new(LAST_SHELL)
    };
    Chosen {
        program: program.to_path_buf(),
        not_the_named: Some(why),
    }
}
