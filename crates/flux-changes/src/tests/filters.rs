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

/// The error names the pair it could not read, counted from 1.
#[test]
fn a_pair_that_cannot_be_read_is_named_by_its_place() {
    let cases: [(&[u8], usize, &str); 3] = [
        (
            b"local\0filter.a.clean\0local\0filter.\0",
            2,
            "a key that is not `filter.<name>.<key>`",
        ),
        (
            b"local\0filter..clean\0",
            1,
            "a key that is not `filter.<name>.<key>`",
        ),
        (
            b"local\0filter.a.clean\0global\0filter.b.clean\0worktree\0",
            3,
            "a scope with no key after it",
        ),
    ];
    for (listed, at, why) in cases {
        let unread = filters::parse(listed, End::Whole).unwrap_err();
        assert_eq!((unread.at, unread.why), (at, why), "{listed:?}");
    }
}
