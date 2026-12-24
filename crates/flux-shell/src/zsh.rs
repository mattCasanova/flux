use std::ffi::OsString;

use crate::constants::{ZDOTDIR, ZSH_THEIR_ZDOTDIR};
use crate::launch::{Launch, Marks};

// zsh reads its first startup file in the folder `ZDOTDIR` names: so
// it is started with Flux's there, which puts `ZDOTDIR` back before
// it reads another. Nothing is typed into the shell, and no file of
// the person's is changed.
pub(crate) fn with_marks(mut launch: Launch, marks: Marks<'_>) -> Launch {
    launch
        .set
        .push((ZDOTDIR.into(), marks.scripts.zsh().into()));
    match marks.zdotdir {
        Some(theirs) => launch.set.push((ZSH_THEIR_ZDOTDIR.into(), theirs.into())),
        // Not set is said by its not being there.
        None => launch.unset.push(OsString::from(ZSH_THEIR_ZDOTDIR)),
    }
    launch
}
