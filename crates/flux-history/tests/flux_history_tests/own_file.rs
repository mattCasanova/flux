use flux_history::{Begins, ENDS_A_CUT_LINE, Entry, of_flux, own_line};

use crate::helpers::{entry, said};

const START: Begins = Begins::AtTheStart;

// `echo "a\nb"` holds a backslash and an `n`, and no line's end.
#[test]
fn a_command_comes_back_as_it_was_run_each_on_a_line_of_its_own() {
    let commands = [
        "for f in *; do\n  echo $f\ndone",
        r#"echo "a\nb""#,
        r"printf '%s\\n' x \",
        "a\\\nb",
        "echo voil\u{e0}",
        ": 5:0;true",
        "ends in a blank ",
    ];
    let ran: Vec<(&str, Option<u64>)> = commands.into_iter().zip((7..).map(Some)).collect();
    let file: String = ran.iter().map(|ran| own_line(&entry(*ran))).collect();
    assert_eq!(file.lines().count(), commands.len(), "{file:?}");
    assert_eq!(said(&of_flux(file.as_bytes(), START)), ran);
}

#[test]
fn it_is_written_as_the_old_flux_wrote_it() {
    let line = own_line(&entry(("cargo test\n--all \\", Some(1_800_000_000))));
    assert_eq!(line, ": 1800000000:0;cargo test\\n--all \\\\\n");
    assert_eq!(own_line(&entry(("a\nb", None))), "a\\nb\n");
}

// From before Flux kept times, when only `\n` meant anything.
#[test]
fn a_line_with_no_time_is_read_as_it_was_written() {
    let file = b"ls\n: 1700000000:0;git pull\nprintf 'a\\\\tb'\necho x\\ny\n: soon:0;ls\n: 5;ls\n";
    assert_eq!(
        said(&of_flux(file, START)),
        [
            ("ls", None),
            ("git pull", Some(1_700_000_000)),
            (r"printf 'a\\tb'", None),
            ("echo x\ny", None),
            (": soon:0;ls", None),
            (": 5;ls", None),
        ]
    );
}

#[test]
fn half_a_line_is_no_command_at_the_end_nor_where_the_bytes_begin_anywhere() {
    let file = b"m -rf build\n: 1:0;ls\n: 2:0;rm -rf bui";
    assert_eq!(said(&of_flux(file, Begins::Anywhere)), [("ls", Some(1))]);
    assert_eq!(of_flux(b": 2:0;rm -rf bui", START), []);
    assert_eq!(of_flux(b"\n", START), []);
    assert_eq!(of_flux(b"", Begins::Anywhere), []);
    let ended = [": 2:0;rm -rf bui", ENDS_A_CUT_LINE, ": 3:0;ls\n"].concat();
    assert_eq!(said(&of_flux(ended.as_bytes(), START)), [("ls", Some(3))]);
}

#[test]
fn what_no_history_keeps_is_no_entry_whichever_file_or_shell_said_it() {
    let too_long = vec![b'a'; 64 * 1024 + 1];
    for none in [
        &b""[..],
        b"   ",
        b" export TOKEN=x",
        b"\tls",
        b"\n",
        b"echo \xff\xfe",
        b"echo \0",
        &too_long,
    ] {
        assert_eq!(Entry::of(none.to_vec(), Some(1)), None);
    }
    assert!(Entry::of(vec![b'a'; 64 * 1024], None).is_some());
    let file = b": 1:0; secret\n: 2:0;\xff\n: 3:0;ls\n";
    assert_eq!(said(&of_flux(file, START)), [("ls", Some(3))]);
}
