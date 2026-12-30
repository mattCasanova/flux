use std::fmt::{self, Debug, Formatter};

use crate::bash_file::of_bash;
use crate::entry::Entry;
use crate::fish_file::of_fish;
use crate::lines::Begins;
use crate::zsh_file::of_zsh;

// Which shell wrote a file of the commands it ran: each writes its own
// way, and nothing in a file says whose it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrote {
    Zsh,
    Bash,
    Fish,
}

// What a shell's file holds, oldest first.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct OfShell {
    pub entries: Vec<Entry>,
    // A byte was marked as hidden that zsh hides none by. The mark is left
    // out, and what is after it is kept as it is: a line's end above all, so
    // that two commands do not become one. No other shell hides a byte.
    pub is_damaged: bool,
}

// Not how many there are, either.
impl Debug for OfShell {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

#[must_use]
pub fn of_shell(wrote: Wrote, bytes: &[u8], begins: Begins) -> OfShell {
    let entries = match wrote {
        Wrote::Zsh => return of_zsh(bytes, begins),
        Wrote::Bash => of_bash(bytes, begins),
        Wrote::Fish => of_fish(bytes, begins),
    };
    OfShell {
        entries,
        is_damaged: false,
    }
}
