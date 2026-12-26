use flux_changes::{End, Why, filters};

#[test]
fn only_the_repository_s_own_filter_drivers_are_named() {
    let listed = b"global\0filter.lfs.clean\0system\0filter.sys.process\0local\0filter.lfs.clean\0\
                   local\0filter.with.dots.smudge\0worktree\0filter.tree.process\0local\0filter.lfs.required\0";
    let names = filters(listed, End::Whole).unwrap_or_else(|unread| panic!("{unread}"));
    assert_eq!(names, [&b"lfs"[..], b"tree", b"with.dots"]);
    assert_eq!(filters(b"", End::Whole), Ok(Vec::new()));
}

#[test]
fn a_pair_that_cannot_be_read_is_named_by_its_place() {
    let cases: [(&[u8], usize, Why); 5] = [
        (b"local\0", 1, Why::ScopeAlone),
        (b"local\0filter.clean\0", 1, Why::NotAFilter),
        (
            b"local\0filter.a.clean\0local\0filter.\0",
            2,
            Why::NotAFilter,
        ),
        (b"local\0filter..clean\0", 1, Why::NotAFilter),
        (
            b"local\0filter.a.clean\0global\0filter.b.clean\0worktree\0",
            3,
            Why::ScopeAlone,
        ),
    ];
    for (listed, at, why) in cases {
        let unread = filters(listed, End::Whole).expect_err("it is refused");
        assert_eq!((unread.at, unread.why), (at, why), "{listed:?}");
    }
}
