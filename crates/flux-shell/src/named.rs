//! A path the environment may name.

use std::ffi::OsString;
use std::path::PathBuf;

/// The path a variable of the environment names, or `otherwise`
/// when the variable is unset or empty. (An empty `HISTFILE` names
/// no file; read as a path it would be the folder Flux was started
/// in.) The value is taken as it is, text or not: a path need not
/// be Unicode.
pub(crate) fn path_or(
    named: Option<OsString>,
    otherwise: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    match named.filter(|named| !named.is_empty()) {
        Some(named) => Some(PathBuf::from(named)),
        None => otherwise(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usual() -> PathBuf {
        PathBuf::from("/home/me/.zsh_history")
    }

    #[test]
    fn a_named_path_is_used_as_it_is() {
        let named = Some(OsString::from("/data/history"));
        assert_eq!(
            path_or(named, || Some(usual())),
            Some(PathBuf::from("/data/history"))
        );
    }

    #[test]
    fn unset_or_empty_gives_the_usual_place() {
        assert_eq!(path_or(None, || Some(usual())), Some(usual()));
        assert_eq!(
            path_or(Some(OsString::new()), || Some(usual())),
            Some(usual())
        );
        assert_eq!(path_or(None, || None), None);
        assert_eq!(path_or(Some(OsString::new()), || None), None);
    }

    #[test]
    fn the_usual_place_is_not_asked_for_when_a_path_is_named() {
        let named = Some(OsString::from("/data/history"));
        let mut asked = false;
        let path = path_or(named, || {
            asked = true;
            None
        });
        assert_eq!(path, Some(PathBuf::from("/data/history")));
        assert!(!asked);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_unicode_is_used_and_not_swapped_for_the_usual_one() {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let raw = b"/data/hist\xffory".to_vec();
        let named = OsString::from_vec(raw.clone());
        assert!(named.to_str().is_none());
        let path = path_or(Some(named), || Some(usual())).unwrap();
        assert_eq!(path.as_os_str().as_bytes(), raw.as_slice());
    }
}
