use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;

use crate::constants::{FILTER, FILTER_OFF, GITS_OWN, KEPT, SET};

pub(super) fn taken_off(name: &OsStr) -> bool {
    name.as_bytes().starts_with(GITS_OWN) && !KEPT.iter().any(|kept| name == *kept)
}

// A repository's filter programs cannot be named in advance: they are
// found (`calls.rs`), and each is given none here. A name with `=` in it,
// which `-c` would cut short, is refused there.
pub(super) fn filters_off(names: &[OsString]) -> Vec<OsString> {
    let settings = names.iter().flat_map(|name| {
        FILTER_OFF.map(|off| {
            let mut setting = OsString::from(FILTER);
            setting.push(name);
            setting.push(".");
            setting.push(off);
            [OsString::from(SET), setting]
        })
    });
    settings.flatten().collect()
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};

    use super::{filters_off, taken_off};

    #[test]
    fn every_name_of_git_s_is_taken_off_but_the_four_kept() {
        for kept in [
            "GIT_CONFIG_GLOBAL",
            "GIT_CONFIG_SYSTEM",
            "GIT_CONFIG_NOSYSTEM",
            "GIT_CEILING_DIRECTORIES",
            "PATH",
            "HOME",
            "MY_GIT_DIR",
            "git_dir",
        ] {
            assert!(!taken_off(OsStr::new(kept)), "{kept}");
        }
        for off in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_KEY_0",
            "GIT_CONFIG_PARAMETERS",
            "GIT_EXTERNAL_DIFF",
            "GIT_SSH_COMMAND",
            "GIT_ALLOW_PROTOCOL",
            "GIT_TRACE",
            "GIT_A_NAME_GIT_ADDS_NEXT_YEAR",
            "GIT_",
        ] {
            assert!(taken_off(OsStr::new(off)), "{off}");
        }
    }

    #[test]
    fn a_filter_driver_is_given_no_program_of_any_kind() {
        let off = filters_off(&[OsString::from("lfs"), OsString::from("a.b")]);
        let off: Vec<&str> = off.iter().filter_map(|arg| arg.to_str()).collect();
        let settings = [
            "filter.lfs.clean=",
            "filter.lfs.smudge=",
            "filter.lfs.process=",
            "filter.lfs.required=false",
            "filter.a.b.clean=",
            "filter.a.b.smudge=",
            "filter.a.b.process=",
            "filter.a.b.required=false",
        ];
        assert_eq!(off, settings.map(|setting| ["-c", setting]).concat());
    }
}
