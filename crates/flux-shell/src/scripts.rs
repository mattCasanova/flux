use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::constants::{ZSH, ZSH_FILES};

// A file a shell reads as it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptFile {
    pub path: PathBuf,
    pub contents: &'static str,
}

// Every shell's script files as they are to be under a folder, here
// or on another machine: this crate writes none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scripts {
    zsh: PathBuf,
    files: Vec<ScriptFile>,
}

// That the files are there. Its fields are private and `Scripts`
// alone makes one, so no shell is started by files nobody wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenScripts {
    zsh: PathBuf,
}

impl Scripts {
    #[must_use]
    pub fn under(folder: &Path) -> Self {
        let zsh = folder.join(folder_name(ZSH, &ZSH_FILES));
        let files = ZSH_FILES
            .iter()
            .map(|(name, contents)| ScriptFile {
                path: zsh.join(name),
                contents,
            })
            .collect();
        Self { zsh, files }
    }

    #[must_use]
    pub fn files(&self) -> &[ScriptFile] {
        &self.files
    }

    // `write` is called with each file, and sees that it is there with
    // these contents or says why it could not. One that is there
    // already may have been changed since it was written.
    pub fn write<E, W>(self, write: W) -> Result<WrittenScripts, E>
    where
        W: FnMut(&ScriptFile) -> Result<(), E>,
    {
        self.files.iter().try_for_each(write)?;
        Ok(WrittenScripts { zsh: self.zsh })
    }
}

impl WrittenScripts {
    pub(crate) fn zsh(&self) -> &Path {
        &self.zsh
    }
}

// The files' own names are the shell's to say, so it is their folder
// that is named by what is in them: two versions of Flux that differ
// in any of them never share one.
fn folder_name(shell: &str, files: &[(&str, &str)]) -> String {
    let mut hasher = DefaultHasher::new();
    files.hash(&mut hasher);
    format!("{shell}-{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::folder_name;

    #[test]
    fn a_folder_is_named_for_its_shell_and_for_all_that_is_in_its_files() {
        let files = [("a", "one"), ("b", "two")];
        let name = folder_name("zsh", &files);
        assert_eq!(name, folder_name("zsh", &files));
        assert_eq!(name.len(), "zsh-".len() + 16);
        for other in [
            [("a", "one"), ("b", "two ")],
            [("a", "One"), ("b", "two")],
            [("a", "one"), ("c", "two")],
            [("b", "two"), ("a", "one")],
            [("a", "onet"), ("b", "wo")],
        ] {
            assert_ne!(name, folder_name("zsh", &other), "{other:?}");
        }
    }
}
