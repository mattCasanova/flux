use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::constants::{
    FISH_ASKS_NOTHING, FISH_ESCAPE, FISH_FEATURES, FISH_INIT, FISH_QUOTE, FISH_READS, FISH_SCRIPT,
};
use crate::launch::{Launch, Marks};

// fish reads the person's config first, then the command Flux hands
// it. Nothing is typed into the shell, and no file of the person's
// is changed.
pub(crate) fn with_marks(mut launch: Launch, marks: Marks<'_>) -> Launch {
    let script = marks.scripts.fish().join(FISH_SCRIPT);
    launch.arguments.push(FISH_FEATURES.into());
    launch.arguments.push(FISH_ASKS_NOTHING.into());
    launch.arguments.push(FISH_INIT.into());
    launch.arguments.push(reads(&script));
    launch
}

fn reads(script: &Path) -> OsString {
    let mut command = FISH_READS.to_vec();
    command.push(FISH_QUOTE);
    for &byte in script.as_os_str().as_bytes() {
        if byte == FISH_QUOTE || byte == FISH_ESCAPE {
            command.push(FISH_ESCAPE);
        }
        command.push(byte);
    }
    command.push(FISH_QUOTE);
    OsStr::from_bytes(&command).to_owned()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::reads;

    #[test]
    fn a_path_is_quoted_as_fish_reads_quotes() {
        for (path, command) in [
            ("/a/marks.fish", "source '/a/marks.fish'"),
            ("/it's/a b/$HOME", r"source '/it\'s/a b/$HOME'"),
            (r"/back\slash", r"source '/back\\slash'"),
        ] {
            assert_eq!(reads(Path::new(path)), command, "{path}");
        }
    }
}
