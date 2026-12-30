use std::ffi::OsString;

use crate::constants::{BASH_AS_LOGIN, BASH_POSIX, BASH_RCFILE, BASH_SAID, BASH_STARTUP};
use crate::launch::{Launch, Marks};

// bash reads the file it is started with in the place of the person's
// `.bashrc`, and Flux's reads theirs. A login bash reads no such file:
// one that is to be a login shell runs Flux's `login.bash` first, which
// is handed Flux's file, the login name and the bash, and becomes the
// shell. Nothing is typed into the shell, and no file of the person's
// is changed.
pub(crate) fn with_marks(mut launch: Launch, marks: Marks<'_>) -> Launch {
    let folder = marks.scripts.bash();
    let startup = OsString::from(folder.join(BASH_STARTUP));
    launch.unset.extend(BASH_SAID.map(OsString::from));
    let Some(login_name) = launch.arg0.take() else {
        launch.arguments.extend([BASH_RCFILE.into(), startup]);
        return launch;
    };
    launch.arguments.extend([
        BASH_POSIX.into(),
        folder.join(BASH_AS_LOGIN).into(),
        startup,
        login_name,
        launch.program.clone().into(),
    ]);
    launch
}
