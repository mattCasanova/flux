//! Shapes that may hide a dropped error, counted.
//!
//! Each of these is often right and sometimes a swallowed error,
//! and only a reader can tell which. So they are not refused: the
//! number of each in shipped code is written in `limits.rs`, and it
//! may only go down. A new one fails here until it is written
//! another way (or the number is raised, which the tripwire makes
//! the change say in `loosened.md`). One taken out fails here too,
//! until the number is lowered in the same change, so the number is
//! always today's. See `docs/architecture-rules.md`, "Counts".

use crate::arms::{self, find_top};
use crate::known;
use crate::limits;
use crate::scan::{Squeezed, is_word};
use crate::source::SourceFile;
use crate::swallowed::{Looks, is_dropped};

/// How many of the `needles` are in the file's shipped code.
fn uses(file: &SourceFile, needles: &[&str]) -> usize {
    known::uses(file, needles, false).len()
}

/// The block that opens at the first `{` outside brackets after
/// `from`, and what follows it.
fn block_after(code: &Squeezed, from: usize) -> Option<(&str, &str)> {
    let text = code.text();
    let open = find_top(text, from, text.len(), "{")?;
    let close = code.closing(open)?;
    Some((
        code.slice(open..close + 1),
        code.slice(close + 1..text.len()),
    ))
}

/// The `if let Ok(…) = …` in the file's shipped code with no `else`:
/// what happens on `Err` is nothing, and nothing says so.
fn if_let_ok_without_else(file: &SourceFile) -> usize {
    let text = file.squeezed.text();
    known::uses(file, &["let Ok("], false)
        .into_iter()
        .filter(|(at, _)| !known::places(arms::head(text, *at), "if").is_empty())
        .filter(|(at, _)| {
            let after = block_after(&file.squeezed, *at).map(|(_, after)| after);
            !after.is_some_and(|after| after.starts_with("else"))
        })
        .count()
}

/// The `let Ok(…) = … else { … }` in the file's shipped code whose
/// `else` logs nothing.
fn let_ok_else_without_log(file: &SourceFile) -> usize {
    let text = file.squeezed.text();
    let looks = Looks::of(file);
    known::uses(file, &["let Ok("], false)
        .into_iter()
        .filter(|(at, _)| {
            let head = arms::head(text, *at);
            known::places(head, "if").is_empty() && known::places(head, "while").is_empty()
        })
        .filter(|(at, _)| {
            let otherwise = find_top(text, *at, text.len(), "else{");
            let block = otherwise.and_then(|at| block_after(&file.squeezed, at));
            block.is_some_and(|(block, _)| !looks.logs(block))
        })
        .count()
}

/// The arms in the file's shipped code that take everything else
/// and do nothing: `_ => {}`, `_ => ()`, `_rest => {}`.
fn empty_catch_alls(file: &SourceFile) -> usize {
    let text = file.squeezed.text();
    ["=>{}", "=>()"]
        .iter()
        .flat_map(|empty| text.match_indices(empty).map(|(at, _)| at))
        .filter(|at| !file.in_tests(*at))
        .filter(|at| {
            let before = text.get(..*at).unwrap_or("");
            let name = before.rsplit(|c: char| !is_word(c)).next().unwrap_or("");
            is_dropped(name)
        })
        .count()
}

/// Hold today's count of one shape to its number in `limits.rs`.
fn hold(what: &str, name: &str, limit: usize, count: fn(&SourceFile) -> usize) {
    let by_file: Vec<(usize, &str)> = known::flux_files()
        .map(|file| (count(file), file.name.as_str()))
        .filter(|(count, _)| *count > 0)
        .collect();
    let now: usize = by_file.iter().map(|(count, _)| count).sum();
    let listed: Vec<String> = by_file
        .iter()
        .map(|(count, name)| format!("{count:>4} {name}"))
        .collect();
    assert!(
        now <= limit,
        "{what}: {now} in shipped code, and {name} in limits.rs allows {limit}.\n\
         This count only goes down. Handle the error where the new one is \
         (log what was expected and what came, or return it).\n{}",
        listed.join("\n")
    );
    assert!(
        now >= limit,
        "{what}: {now} in shipped code, fewer than the {limit} that {name} in limits.rs allows.\n\
         Lower {name} to {now} in this change, so the gain is kept."
    );
}

/// `.ok()` (and `Result::ok` handed to a `filter_map`) turns an
/// error into `None`. Counted, and only down.
#[test]
fn ok_calls_only_go_down() {
    hold("`.ok()`", "OK_CALLS", limits::OK_CALLS, |file| {
        uses(file, &[".ok()", "Result::ok"])
    });
}

/// `if let Ok(…)` with no `else`. Counted, and only down.
#[test]
fn if_let_ok_without_else_only_goes_down() {
    hold(
        "`if let Ok(…)` with no `else`",
        "IF_LET_OK_NO_ELSE",
        limits::IF_LET_OK_NO_ELSE,
        if_let_ok_without_else,
    );
}

/// `let Ok(…) = … else { … }` that logs nothing. Counted, and only
/// down.
#[test]
fn let_ok_else_without_log_only_goes_down() {
    hold(
        "`let Ok(…) = … else` with no log",
        "LET_OK_ELSE_NO_LOG",
        limits::LET_OK_ELSE_NO_LOG,
        let_ok_else_without_log,
    );
}

/// `unwrap_or_default()` (and `unwrap_or_else(Default::default)`)
/// puts an empty value where an error or a `None` was. Counted, and only down.
#[test]
fn unwrap_or_default_only_goes_down() {
    hold(
        "`unwrap_or_default()`",
        "UNWRAP_OR_DEFAULTS",
        limits::UNWRAP_OR_DEFAULTS,
        |file| {
            uses(
                file,
                &["unwrap_or_default()", "unwrap_or_else(Default::default)"],
            )
        },
    );
}

/// `_ => {}`, `_ => ()` and `_name => {}`: every other case, with
/// nothing done.
/// Counted, and only down.
#[test]
fn empty_catch_alls_only_go_down() {
    hold(
        "`_ => {}` and `_ => ()`",
        "EMPTY_CATCH_ALLS",
        limits::EMPTY_CATCH_ALLS,
        empty_catch_alls,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> SourceFile {
        SourceFile::of("crates/flux-x/src/a.rs", text)
    }

    #[test]
    fn the_plain_shapes_are_counted_in_shipped_code_only() {
        let text = concat!(
            "fn a() {\n",
            "    let n = read().ok();\n",
            "    let m = parse() . ok ();\n",
            "    let s = name().unwrap_or_default();\n",
            "    match n {\n",
            "        Some(1) => one(),\n",
            "        _ => {}\n",
            "    }\n",
            "    match m {\n",
            "        Some(1) => one(),\n",
            "        _ => (),\n",
            "    }\n",
            "}\n",
            "// x.ok()\n",
            "#[cfg(test)]\n",
            "mod tests {\n",
            "    fn t() { read().ok(); name().unwrap_or_default(); match 1 { _ => {} } }\n",
            "}\n",
        );
        let file = file(text);
        assert_eq!(uses(&file, &[".ok()"]), 2);
        assert_eq!(uses(&file, &["unwrap_or_default()"]), 1);
        assert_eq!(empty_catch_alls(&file), 2);
        assert_eq!(
            uses(
                &self::file("fn a() { x.is_ok(); y.ok_or(1); }\n"),
                &[".ok()"]
            ),
            0
        );
        let empty = |arm: &str| {
            empty_catch_alls(&self::file(&format!("fn a() {{ match x {{ {arm} }} }}\n")))
        };
        assert_eq!(empty("a_ => {}"), 0);
        assert_eq!(empty("_rest => {}"), 1);
        assert_eq!(empty("_rest => ()"), 1);
        assert_eq!(empty("Kind::A => {}"), 0);
        assert_eq!(empty("other => {}"), 0);
    }

    #[test]
    fn the_other_spellings_are_counted_with_the_plain_ones() {
        let oks = |text: &str| uses(&file(text), &[".ok()", "Result::ok"]);
        assert_eq!(
            oks("fn a() { list.into_iter().filter_map(Result::ok); }\n"),
            1
        );
        assert_eq!(oks("fn a() { let n = Result::ok(read()); }\n"), 1);
        assert_eq!(oks("fn a() { read().is_ok(); }\n"), 0);
        let defaults = |text: &str| {
            let needles = ["unwrap_or_default()", "unwrap_or_else(Default::default)"];
            uses(&file(text), &needles)
        };
        assert_eq!(
            defaults("fn a() { read().unwrap_or_else(Default::default); }\n"),
            1
        );
        assert_eq!(
            defaults("fn a() { read().unwrap_or_else(|e| fail(e)); }\n"),
            0
        );
        let quiet = "use log::warn;\nfn a() {\n    let Ok(n) = read() else {\n        warn!(\"unreadable\");\n        return;\n    };\n}\n";
        assert_eq!(let_ok_else_without_log(&file(quiet)), 0);
    }

    #[test]
    fn an_if_let_ok_is_counted_when_it_has_no_else() {
        let count = |text: &str| if_let_ok_without_else(&file(text));
        assert_eq!(
            count("fn a() {\n    if let Ok(n) = read() {\n        use_it(n);\n    }\n}\n"),
            1
        );
        assert_eq!(
            count(
                "fn a() {\n    if ready && let Ok(n) = read(|x| { x }) {\n        use_it(n);\n    }\n    more();\n}\n"
            ),
            1
        );
        assert_eq!(
            count("fn a() {\n    let n = if let Ok(n) = read() { n } else { 0 };\n}\n"),
            0
        );
        assert_eq!(
            count(
                "fn a() {\n    if let Ok(n) = read() {\n        use_it(n);\n    } else {\n        log::warn!(\"unreadable\");\n    }\n}\n"
            ),
            0
        );
        assert_eq!(
            count(
                "fn a() {\n    if x {\n    } else if let Ok(n) = read() {\n        use_it(n);\n    }\n}\n"
            ),
            1
        );
        assert_eq!(
            count(
                "fn a() {\n    while let Ok(n) = rx.try_recv() {\n        use_it(n);\n    }\n}\n"
            ),
            0
        );
        assert_eq!(
            count("fn a() {\n    let Ok(n) = read() else { return };\n}\n"),
            0
        );
        assert_eq!(
            count("fn a() {\n    if let Some(n) = find() {\n        use_it(n);\n    }\n}\n"),
            0
        );
    }

    #[test]
    fn a_let_ok_else_is_counted_when_its_else_logs_nothing() {
        let count = |text: &str| let_ok_else_without_log(&file(text));
        assert_eq!(
            count("fn a() {\n    let Ok(n) = read() else { return };\n}\n"),
            1
        );
        assert_eq!(
            count(
                "fn a() {\n    let Ok(n) = read(|x| { x }) else {\n        return None;\n    };\n}\n"
            ),
            1
        );
        assert_eq!(
            count(
                "fn a() {\n    let Ok(n) = read() else {\n        log::warn!(\"unreadable\");\n        return;\n    };\n}\n"
            ),
            0
        );
        assert_eq!(
            count(
                "fn a() {\n    if let Ok(n) = read() {\n        use_it(n);\n    } else {\n        stop();\n    }\n}\n"
            ),
            0
        );
        assert_eq!(
            count("fn a() {\n    while let Ok(n) = rx.try_recv() {}\n    if x {} else {}\n}\n"),
            0
        );
    }
}
