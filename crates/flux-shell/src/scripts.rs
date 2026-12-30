use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use crate::constants::{BASH, BASH_FILES, FISH, FISH_FILES, ZSH, ZSH_FILES};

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
    fish: PathBuf,
    bash: PathBuf,
    files: Vec<ScriptFile>,
}

// That the files are there. Its fields are private and `Scripts`
// alone makes one, so no shell is started by files nobody wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenScripts {
    zsh: PathBuf,
    fish: PathBuf,
    bash: PathBuf,
}

impl Scripts {
    #[must_use]
    pub fn under(folder: &Path) -> Self {
        let zsh = folder.join(folder_name(ZSH, &ZSH_FILES));
        let fish = folder.join(folder_name(FISH, &FISH_FILES));
        let bash = folder.join(folder_name(BASH, &BASH_FILES));
        let mut files = files_in(&zsh, &ZSH_FILES);
        files.extend(files_in(&fish, &FISH_FILES));
        files.extend(files_in(&bash, &BASH_FILES));
        Self {
            zsh,
            fish,
            bash,
            files,
        }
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
        Ok(WrittenScripts {
            zsh: self.zsh,
            fish: self.fish,
            bash: self.bash,
        })
    }
}

impl WrittenScripts {
    pub(crate) fn zsh(&self) -> &Path {
        &self.zsh
    }

    pub(crate) fn fish(&self) -> &Path {
        &self.fish
    }

    pub(crate) fn bash(&self) -> &Path {
        &self.bash
    }
}

fn files_in(folder: &Path, named: &'static [(&'static str, &'static str)]) -> Vec<ScriptFile> {
    named
        .iter()
        .map(|(name, contents)| ScriptFile {
            path: folder.join(name),
            contents,
        })
        .collect()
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
