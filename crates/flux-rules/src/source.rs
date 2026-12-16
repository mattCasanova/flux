//! The source files of the workspace, as the rules read them.

use std::path::{Path, PathBuf};

/// One `.rs` file of the workspace.
pub(crate) struct SourceFile {
    /// Its path from the top of the repository, for messages.
    pub(crate) name: String,
    pub(crate) lines: Vec<String>,
}

impl SourceFile {
    /// The line (counted from 0) where the file's own `#[cfg(test)]`
    /// module opens, if it has one written in the file.
    pub(crate) fn tests_start(&self) -> Option<usize> {
        self.lines.windows(2).position(|pair| {
            let [mark, opens] = pair else { return false };
            mark == "#[cfg(test)]" && opens.starts_with("mod ") && opens.ends_with('{')
        })
    }
}

/// The top of the repository.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("this crate is two folders below the top")
        .to_path_buf()
}

/// Every `.rs` file under `crates/`, in path order.
pub(crate) fn files() -> Vec<SourceFile> {
    let root = root();
    let mut paths = Vec::new();
    rust_files_under(&root.join("crates"), &mut paths);
    paths.sort();
    assert!(paths.len() > 100, "found only {} files", paths.len());
    paths
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).expect("a source file is readable text");
            let name = path
                .strip_prefix(&root)
                .expect("found under the root")
                .display()
                .to_string();
            SourceFile {
                name,
                lines: text.lines().map(str::to_string).collect(),
            }
        })
        .collect()
}

fn rust_files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("a source folder is readable") {
        let path = entry.expect("a folder entry is readable").path();
        if path.is_dir() {
            rust_files_under(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}
