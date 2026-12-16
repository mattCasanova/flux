//! The scanner, tried on what would fool a plain search.

use super::{Squeezed, code};

#[test]
fn comments_are_blanked_and_line_breaks_kept() {
    assert_eq!(code("a // b\nc"), "a     \nc");
    assert_eq!(code("a /* b\n c */ d"), "a     \n      d");
    assert_eq!(code("a /* b /* c */ d */ e"), "a                   e");
    assert_eq!(
        code("/// assert!(x)\nfn f() {}"),
        "              \nfn f() {}"
    );
}

#[test]
fn the_insides_of_strings_are_blanked() {
    assert_eq!(code(r#"a("x // y") + b"#), r#"a("      ") + b"#);
    assert_eq!(code(r#"a("x \" y") + b"#), r#"a("      ") + b"#);
    assert_eq!(code("a(\"x\ny\")"), "a(\" \n \")");
    assert_eq!(code(r#"b"xy" c"zz""#), r#"b"  " c"  ""#);
}

#[test]
fn raw_strings_end_at_their_own_hashes() {
    assert_eq!(
        code(r##"r#"a "quoted" b"# + c"##),
        r##"r#"            "# + c"##
    );
    assert_eq!(code(r#"br"a\" + c"#), r#"br"  " + c"#);
    assert_eq!(code(r#"r"a" + r#type + "b""#), r#"r" " + r#type + " ""#);
    // A name that ends in `r` starts no raw string.
    assert_eq!(code(r#"for"a""#), r#"for" ""#);
}

#[test]
fn a_char_is_blanked_and_a_lifetime_is_not() {
    assert_eq!(code("f('\"', x)"), "f(' ', x)");
    assert_eq!(
        code(r"f('\'', '\\', '\u{1F600}')"),
        "f('  ', '  ', '         ')"
    );
    assert_eq!(
        code("fn f<'a>(x: &'a str) -> &'a str"),
        "fn f<'a>(x: &'a str) -> &'a str"
    );
    assert_eq!(code("impl<'a> A<'a> for B<'_>"), "impl<'a> A<'a> for B<'_>");
    assert_eq!(code("m('a', 'b')"), "m(' ', ' ')");
}

#[test]
fn squeezing_takes_out_white_space_but_keeps_words_apart() {
    let squeezed = Squeezed::of("# [ cfg ( test ) ]\npub mod a ;\ninclude ! (x)");
    assert_eq!(squeezed.text(), "#[cfg(test)]pub mod a;include!(x)");
    assert_eq!(squeezed.line(0), 1);
    assert_eq!(squeezed.line(12), 2);
    assert_eq!(squeezed.finds("include!").len(), 1);
    assert_eq!(squeezed.line(squeezed.finds("include!")[0]), 3);
    assert!(Squeezed::of("my_include!(x)").finds("include!").is_empty());
    assert_eq!(Squeezed::of("else include!(x)").finds("include!").len(), 1);
}

#[test]
fn attributes_are_found_whole() {
    let squeezed = Squeezed::of("#![a]\n#[b(c[0],\n d)]\nfn f(x: [u8; 2]) { x[0] }");
    let texts: Vec<&str> = squeezed
        .attribute_texts()
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert_eq!(texts, ["#![a]", "#[b(c[0],d)]"]);
}

#[test]
fn a_test_region_is_the_whole_item_under_the_mark() {
    let region = |code: &str| {
        let squeezed = Squeezed::of(code);
        let regions = squeezed.test_regions();
        squeezed.slice(regions[0].clone()).to_string()
    };
    assert_eq!(
        region("#[cfg(test)]\nmod t { fn a() { b() } }\nfn c() {}"),
        "#[cfg(test)]mod t{fn a(){b()}}"
    );
    assert_eq!(
        region("#[cfg(test)]\nmod t;\nfn c() {}"),
        "#[cfg(test)]mod t;"
    );
    assert_eq!(
        region("#[cfg(test)]\npub(crate) fn a(x: [u8; 2]) {}\nfn c() {}"),
        "#[cfg(test)]pub(crate)fn a(x:[u8;2]){}"
    );
    assert_eq!(
        region("#[test]\n#[should_panic]\nfn a() {}\nfn c() {}"),
        "#[test]#[should_panic]fn a(){}"
    );
    // A field or a statement under the mark covers nothing more.
    assert_eq!(
        region("struct A {\n#[cfg(test)]\na: u8 }\nfn c() { d() }"),
        "#[cfg(test)]"
    );
    assert_eq!(
        region("fn c() {\n#[cfg(test)]\nlet a = 1;\nd() }"),
        "#[cfg(test)]"
    );
}

#[test]
fn a_file_is_all_tests_only_by_what_it_opens_with() {
    assert!(Squeezed::of("#![cfg(test)]\nfn a() {}").opens_as_all_tests());
    assert!(
        Squeezed::of(&code(
            "//! Doc.\n#![expect(x)]\n#![cfg(all(test, unix))]\nfn a() {}"
        ))
        .opens_as_all_tests()
    );
    assert!(!Squeezed::of("mod empty {\n    #![cfg(test)]\n}\nfn a() {}").opens_as_all_tests());
    assert!(!Squeezed::of("#![cfg(any(test, unix))]\nfn a() {}").opens_as_all_tests());
    assert!(!Squeezed::of("fn a() {}").opens_as_all_tests());
}

#[test]
fn test_and_something_marks_a_region_but_test_or_something_does_not() {
    let regions = |code: &str| Squeezed::of(code).test_regions().len();
    assert_eq!(regions("#[cfg(all(test, unix))]\nmod t {}"), 1);
    assert_eq!(regions("#[cfg(any(test, unix))]\nmod t {}"), 0);
    assert_eq!(regions("#[cfg(not(test))]\nmod t {}"), 0);
}

#[test]
fn a_build_time_check_is_found_whole() {
    let checks = |code: &str| {
        let squeezed = Squeezed::of(code);
        let found = squeezed.build_time_checks();
        found
            .into_iter()
            .map(|range| squeezed.slice(range).to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        checks("const _: () = assert!(A <= B);\nfn a() {}"),
        ["const _:()=assert!(A<=B);"]
    );
    assert_eq!(
        checks("const _: () = {\n    assert!(A);\n    assert!(B);\n};\nfn a() {}"),
        ["const _:()={assert!(A);assert!(B);}"]
    );
    assert_eq!(checks("const A: () = assert!(B);"), [""; 0]);
}

#[test]
fn the_rest_of_a_line_stops_at_the_line() {
    let squeezed = Squeezed::of("#[a]\nfn one(x: u8) {\n    two();\n}");
    assert_eq!(squeezed.rest_of_line(4), "fn one(x:u8){");
    assert_eq!(squeezed.rest_of_line(squeezed.finds("two")[0]), "two();");
}
