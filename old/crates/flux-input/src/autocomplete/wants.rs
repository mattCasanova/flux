//! What a word is offered, by the command it is typed after: the
//! start of Autocomplete v2, which knows what each command takes. A
//! command it does not know is offered paths, as a shell offers them
//! for a command it has no completion of its own for.

use super::Token;

/// What a word is offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    /// The entries of a folder, every kind.
    Paths,
    /// Folders only: `cd`.
    Folders,
    /// The repository's branches: the first word after `git checkout`
    /// or `git switch`. Not after an option (`git checkout -b`, whose
    /// word is a new name), nor a second word (`git checkout main --`,
    /// whose words are paths).
    Branches,
}

impl Token<'_> {
    /// What this word is offered.
    #[must_use]
    pub fn wants(&self) -> Wants {
        match (self.command.as_str(), self.args.as_slice()) {
            ("cd", _) => Wants::Folders,
            ("git", [sub]) if matches!(sub.as_str(), "checkout" | "switch") => Wants::Branches,
            _ => Wants::Paths,
        }
    }
}
