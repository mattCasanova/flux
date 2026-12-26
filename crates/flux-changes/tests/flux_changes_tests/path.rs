use flux_changes::{GitPath, Why};

#[test]
fn a_path_that_could_leave_the_root_is_refused() {
    let refused = [
        (&b""[..], Why::EmptyPath),
        (b"/etc/passwd", Why::PathFromTheRoot),
        (b"/", Why::PathFromTheRoot),
        (b"..", Why::PathLeadsOut),
        (b"../out", Why::PathLeadsOut),
        (b"a/../../out", Why::PathLeadsOut),
        (b"a/..", Why::PathLeadsOut),
    ];
    for (bytes, why) in refused {
        assert_eq!(GitPath::new(bytes).err(), Some(why), "{bytes:?}");
    }
}

#[test]
fn a_name_of_any_other_bytes_is_a_path() {
    let names: [&[u8]; 9] = [
        b"a..b",
        b"..a",
        b"a/b..",
        b"...",
        b".x/.y",
        b"nested/",
        b"-",
        b"-n\xff",
        b"new\nline\t\x1b.txt",
    ];
    for bytes in names {
        assert!(GitPath::new(bytes).is_ok(), "{bytes:?}");
    }
    assert_ne!(GitPath::new(b"a"), GitPath::new(b"b"));
}

#[test]
fn a_path_s_debug_holds_none_of_its_name() {
    let path = GitPath::new(b"a-secret-name").unwrap_or_else(|why| panic!("{why}"));
    assert!(!format!("{path:?}").contains("secret"));
}
