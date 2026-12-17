//! `git config`'s list of filter settings, written by hand.

use crate::filters;
use crate::records::End;

#[test]
fn only_the_repository_s_own_filter_drivers_are_named() {
    let listed = b"global\0filter.lfs.clean\0system\0filter.sys.process\0local\0filter.lfs.clean\0\
                   local\0filter.with.dots.smudge\0worktree\0filter.tree.process\0local\0filter.lfs.required\0";
    let names = filters::parse(listed, End::Whole).unwrap();
    assert_eq!(names, [&b"lfs"[..], b"tree", b"with.dots"]);
    assert_eq!(
        filters::parse(b"", End::Whole).unwrap(),
        Vec::<Vec<u8>>::new()
    );
    let odd = filters::parse(b"local\0", End::Whole).unwrap_err();
    assert_eq!(odd.why, "a scope with no key after it");
    let bad = filters::parse(b"local\0filter.clean\0", End::Whole).unwrap_err();
    assert_eq!(bad.why, "a key that is not `filter.<name>.<key>`");
}
