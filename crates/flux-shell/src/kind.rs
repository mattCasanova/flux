use std::path::Path;

use crate::constants::KINDS;

// Which shell a program is, by its file's name: what Flux knows how
// to load its script into, and all the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Zsh,
    Fish,
    Bash,
    // A shell Flux has no script for: a plain terminal.
    Plain,
}

impl Kind {
    pub(crate) fn of(program: &Path) -> Self {
        KINDS
            .iter()
            .find(|(name, _)| program.file_name().is_some_and(|file| file == *name))
            .map_or(Self::Plain, |(_, kind)| *kind)
    }
}

// Whether Flux has a script for the shell a program is. One it has
// none for sends no marks whatever is asked of it, so whoever reads
// marks asks this first.
#[must_use]
pub fn sends_marks(program: &Path) -> bool {
    match Kind::of(program) {
        Kind::Zsh | Kind::Fish | Kind::Bash => true,
        Kind::Plain => false,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::Kind;

    #[test]
    fn a_shells_kind_is_its_programs_file_name() {
        for zsh in ["/bin/zsh", "/opt/homebrew/bin/zsh", "zsh"] {
            assert_eq!(Kind::of(Path::new(zsh)), Kind::Zsh, "{zsh}");
        }
        for fish in ["/opt/homebrew/bin/fish", "/usr/bin/fish", "fish"] {
            assert_eq!(Kind::of(Path::new(fish)), Kind::Fish, "{fish}");
        }
        for bash in ["/bin/bash", "/opt/homebrew/bin/bash", "bash"] {
            assert_eq!(Kind::of(Path::new(bash)), Kind::Bash, "{bash}");
        }
        for plain in ["/bin/sh", "/zsh/nu", "/bin/zsh-5.9", "/bin/bash-5", "/", ""] {
            assert_eq!(Kind::of(Path::new(plain)), Kind::Plain, "{plain}");
        }
    }
}
