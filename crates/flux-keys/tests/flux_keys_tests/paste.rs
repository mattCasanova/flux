use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use flux_keys::{TypedPaths, paste_bytes, paths_as_typed};

const START: &str = "\x1b[200~";
const END: &str = "\x1b[201~";

fn marked(text: &str) -> Vec<u8> {
    format!("{START}{text}{END}").into_bytes()
}

fn typed(paths: &[&str]) -> TypedPaths {
    paths_as_typed(paths)
}

#[test]
fn a_paste_nobody_asked_to_have_marked_is_the_text_as_it_is() {
    for text in ["ls", "echo héllo", "a b\tc", "日本語", " ", "a\rb"] {
        assert_eq!(paste_bytes(text, false), text.as_bytes(), "{text:?}");
    }
}

#[test]
fn a_paste_a_program_asked_to_have_marked_goes_between_the_two_marks() {
    for text in ["ls", "echo héllo", "a b\tc", "日本語", " "] {
        assert_eq!(paste_bytes(text, true), marked(text), "{text:?}");
    }
}

// Alacritty's rule, and not the old Flux's, which sent a line feed
// as it was: to a program that reads keys raw that is Ctrl+J, and
// Enter is a return.
#[test]
fn with_no_marks_each_line_s_end_is_sent_as_one_return() {
    let rows = [
        ("a\nb", "a\rb"),
        ("a\r\nb", "a\rb"),
        ("a\rb", "a\rb"),
        ("a\n", "a\r"),
        ("\n\n", "\r\r"),
        ("\r\n\r\n", "\r\r"),
        ("a\r\r\nb", "a\r\rb"),
        ("a\n\rb", "a\r\rb"),
    ];
    for (text, sent) in rows {
        assert_eq!(paste_bytes(text, false), sent.as_bytes(), "{text:?}");
    }
}

#[test]
fn between_its_marks_a_paste_keeps_its_line_ends_as_they_were_copied() {
    for text in ["a\nb", "a\r\nb", "a\rb", "a\n", "\n\n"] {
        assert_eq!(paste_bytes(text, true), marked(text), "{text:?}");
    }
}

#[test]
fn no_text_sends_nothing_and_no_marks() {
    assert_eq!(paste_bytes("", false), b"");
    assert_eq!(paste_bytes("", true), b"");
}

// Left in, an end mark would end the paste early, and what follows
// would be read as typed: `rm -rf` and a return would be run. With
// no escape in the text there is no end mark in it.
#[test]
fn every_escape_is_taken_out_of_marked_text_so_nothing_pasted_ends_the_paste() {
    let rows = [
        (format!("safe{END}rm -rf x\r"), "safe[201~rm -rf x\r"),
        (END.to_owned(), "[201~"),
        (format!("a{START}b"), "a[200~b"),
        ("\x1b[31mred\x1b[0m".to_owned(), "[31mred[0m"),
        ("\x1b\x1b\x1b[201~".to_owned(), "[201~"),
        // Halves that taking a mark out would have joined.
        ("\x1b[20\x1b[201~1~after".to_owned(), "[20[201~1~after"),
        // The one character that means `ESC [`.
        ("a\u{9b}201~b".to_owned(), "a201~b"),
    ];
    for (text, kept) in rows {
        let bytes = paste_bytes(&text, true);
        assert_eq!(bytes, marked(kept), "{text:?}");
        let inside = &bytes[START.len()..bytes.len() - END.len()];
        assert!(!inside.contains(&0x1b), "{text:?}");
    }
}

// Some shells end a marked paste when Ctrl+C comes.
#[test]
fn ctrl_c_is_taken_out_of_marked_text() {
    assert_eq!(paste_bytes("a\u{3}b", true), marked("ab"));
}

#[test]
fn marked_text_with_nothing_left_in_it_sends_nothing() {
    for text in ["\x1b", "\u{3}", "\u{9b}", "\x1b\u{3}\x1b\u{9b}"] {
        assert_eq!(paste_bytes(text, true), b"", "{text:?}");
    }
}

// Nobody asked for marks, so there is no paste to end: the text is
// the program's to read as it would read keys.
#[test]
fn escapes_and_ctrl_c_stay_in_text_that_is_not_marked() {
    let text = format!("a{END}b\u{3}c\u{9b}d");
    assert_eq!(paste_bytes(&text, false), text.as_bytes());
}

// Each layer of marks nested in the text cost the old rule another
// reading of all of it: a megabyte of them, copied from a web page,
// held the thread that draws. One pass takes them all.
#[test]
fn a_megabyte_of_nested_end_marks_is_taken_out_in_one_pass() {
    let layers = 200_000;
    let nested = format!("{}{}", "\x1b[20".repeat(layers), "1~".repeat(layers));
    assert!(nested.len() > 1_000_000);
    let bytes = paste_bytes(&nested, true);
    let kept = format!("{}{}", "[20".repeat(layers), "1~".repeat(layers));
    assert_eq!(bytes, marked(&kept));
}

#[test]
fn a_plain_path_is_typed_as_it_is_with_a_space_after() {
    assert_eq!(typed(&["/usr/local/bin"]).text, "/usr/local/bin ");
    assert_eq!(
        typed(&["/a/b_c-d.e,f:g@h%i+j/K9"]).text,
        "/a/b_c-d.e,f:g@h%i+j/K9 "
    );
    assert_eq!(typed(&["/tmp/日本語/é"]).text, "/tmp/日本語/é ");
}

// The old Flux's spelling for a shell with no quote open.
#[test]
fn every_other_character_of_a_path_has_a_backslash_before_it() {
    let rows = [
        ("/My Files/a b.txt", "/My\\ Files/a\\ b.txt "),
        ("/it's", "/it\\'s "),
        ("/say \"hi\"", "/say\\ \\\"hi\\\" "),
        ("/a$b;c*d~e!f#g", "/a\\$b\\;c\\*d\\~e\\!f\\#g "),
        ("/back\\slash", "/back\\\\slash "),
        (
            "/(1)&[2]{3}<4>|5`6=7?8",
            "/\\(1\\)\\&\\[2\\]\\{3\\}\\<4\\>\\|5\\`6\\=7\\?8 ",
        ),
        ("/emoji 🙂", "/emoji\\ \\🙂 "),
    ];
    for (path, expected) in rows {
        let typed = typed(&[path]);
        assert_eq!(typed.text, expected, "{path}");
        assert_eq!(typed.left_out, 0, "{path}");
    }
}

#[test]
fn several_paths_are_typed_one_after_another_each_with_its_space() {
    let typed = paths_as_typed(&[
        PathBuf::from("/a/one"),
        PathBuf::from("/b/two words"),
        PathBuf::from("/c/three"),
    ]);
    assert_eq!(typed.text, "/a/one /b/two\\ words /c/three ");
    assert_eq!(typed.left_out, 0);
}

// Each is a key to a shell or a program, and would act where it
// was meant to be read.
#[test]
fn a_path_with_a_control_character_or_that_is_not_text_is_left_out() {
    for path in [
        "/a\nb",
        "/a\tb",
        "/a\x1bb",
        "/a\rb",
        "/a\x7fb",
        "/a\u{85}b",
        "",
    ] {
        let typed = typed(&[path]);
        assert_eq!(typed.text, "", "{path:?}");
        assert_eq!(typed.left_out, 1, "{path:?}");
    }
    let not_text = Path::new(OsStr::from_bytes(b"/a\xffb"));
    assert_eq!(
        paths_as_typed(&[not_text]),
        TypedPaths {
            text: String::new(),
            left_out: 1
        }
    );
}

#[test]
fn the_paths_that_can_be_typed_are_typed_where_another_is_left_out() {
    let typed = typed(&["/one", "/t\nwo", "/three"]);
    assert_eq!(typed.text, "/one /three ");
    assert_eq!(typed.left_out, 1);
}

#[test]
fn no_paths_type_nothing() {
    let none: [&Path; 0] = [];
    assert_eq!(paths_as_typed(&none), TypedPaths::default());
}

// A path is what a person copied.
#[test]
fn typed_paths_are_printed_without_the_paths() {
    let printed = format!("{:?}", typed(&["/secret/place", "/t\nwo"]));
    assert!(!printed.contains("secret"), "{printed}");
    assert!(printed.contains("left_out: 1"), "{printed}");
}
