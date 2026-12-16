//! Tests of the swallowed-error rules, each on made-up code.

use super::*;

fn file(text: &str) -> SourceFile {
    SourceFile::of("crates/flux-x/src/a.rs", text)
}

#[test]
fn a_closure_that_drops_its_error_is_found() {
    let found = |text: &str| dropped_in_closures(&file(text)).len();
    assert_eq!(
        found("fn a() { let n = read().unwrap_or_else(|_| 0); }\n"),
        1
    );
    assert_eq!(found("fn a() { read().map_err(|_| Mine::Bad)?; }\n"), 1);
    assert_eq!(found("fn a() { read().or_else(|_e| other())?; }\n"), 1);
    assert_eq!(
        found("fn a() { read().or_else(move |_: Error| other())?; }\n"),
        1
    );
    assert_eq!(
        found("fn a() { var(\"A\").map_or_else(|_| None, Some); }\n"),
        1
    );
    let faults = known::faults(
        &dropped_in_closures(&file(
            "fn a() {\n    read()\n        .map_err(|_| Bad)?;\n}\n",
        )),
        &[],
    );
    assert_eq!(
        faults,
        [
            "crates/flux-x/src/a.rs:3: an error named `_` in a closure, and nothing logged: .map_err(|_| Bad)?;"
        ]
    );
}

#[test]
fn a_closure_that_looks_at_its_error_is_let_be() {
    let found = |text: &str| dropped_in_closures(&file(text)).len();
    assert_eq!(found("fn a() { read().map_err(|e| Mine::Bad(e))?; }\n"), 0);
    assert_eq!(
        found(
            "fn a() {\n    read().unwrap_or_else(|_| {\n        log::warn!(\"no file\");\n        0\n    });\n}\n"
        ),
        0
    );
    // Nothing was in hand: an `Option`'s closure takes nothing.
    assert_eq!(found("fn a() { find().unwrap_or_else(|| 0); }\n"), 0);
    assert_eq!(found("fn a() { find().ok_or_else(|| Mine::None)?; }\n"), 0);
    assert_eq!(found("fn a() { read().map_err(Mine::from)?; }\n"), 0);
    assert_eq!(found("fn a() { list.iter().map(|_| 0); }\n"), 0);
    assert_eq!(
        found("#[cfg(test)]\nmod tests {\n    fn a() { read().unwrap_or_else(|_| 0); }\n}\n"),
        0
    );
}

#[test]
fn an_err_arm_that_drops_its_error_is_found() {
    let found = |arm: &str| {
        let text = format!(
            "fn a() {{\n    match read() {{\n        Ok(n) => n,\n        {arm}\n    }}\n}}\n"
        );
        dropped_in_arms(&file(&text)).len()
    };
    assert_eq!(found("Err(_) => 0,"), 1);
    assert_eq!(found("Err(..) => 0,"), 1);
    assert_eq!(found("Err(_e) => return None,"), 1);
    assert_eq!(found("Err(e) => 0,"), 1);
    assert_eq!(found("Err(error) => { errors += 1; }"), 1);
    assert_eq!(found("Err(e) => return Err(e),"), 0);
    assert_eq!(found("Err(e) => return Err(Mine::Read(e)),"), 0);
    assert_eq!(
        found("Err(e) => return Err(format!(\"unreadable: {e}\")),"),
        0
    );
    assert_eq!(
        // (Written in two parts so that clippy does not read it as
        // a format string of this test's own.)
        found(
            &[
                "Err(e) => {\n            said.push(format!(\"",
                "e:#}\"));\n        }"
            ]
            .join("{")
        ),
        0
    );
    assert_eq!(
        found("Err(e) => return Err(format!(\"unreadable: {error}\")),"),
        1
    );
    assert_eq!(
        found("Err(e) if e.kind() == NotFound => 0,\n        Err(e) => fail(&e),"),
        0
    );
    assert_eq!(
        found("Err(_) => {\n            log::warn!(\"unreadable\");\n            0\n        }"),
        0
    );
    assert_eq!(found("Err(TryRecvError::Empty) => 0,"), 0);
    assert_eq!(
        found(
            "Err(e) => {\n            log::error!(\"read failed: {e}\");\n            0\n        }"
        ),
        0
    );
}

#[test]
fn a_send_thrown_away_is_found() {
    let found = |text: &str| sends::dropped_sends(&file(text)).len();
    assert_eq!(found("fn a() { drop(tx.send(1)); }\n"), 1);
    assert_eq!(found("fn a() { let _ = self.tx.send(1); }\n"), 1);
    assert_eq!(found("fn a() { _ = tx.send(1); }\n"), 1);
    assert_eq!(found("fn a() { tx.send(1).ok(); }\n"), 1);
    assert_eq!(
        found(
            "fn a() {\n    drop(\n        self.events\n            .try_send(Event::Wake(id)),\n    );\n}\n"
        ),
        1
    );
    assert_eq!(found("fn a() { tx.send(1)?; }\n"), 0);
    assert_eq!(
        found("fn a() { if tx.send(1).is_err() { log::warn!(\"gone\"); } }\n"),
        0
    );
    assert_eq!(
        found("fn a() { match tx.send(1) { Ok(()) => {} Err(e) => stop(e) } }\n"),
        0
    );
    assert_eq!(found("fn a() { drop(file); pane.send(b\"x\", now); }\n"), 0);
    assert_eq!(
        found("#[cfg(test)]\nmod tests {\n    fn a() { drop(tx.send(1)); }\n}\n"),
        0
    );
}

#[test]
fn an_error_named_and_then_dropped_is_not_used() {
    let arm = |arm: &str| {
        let text = format!(
            "fn a() {{\n    match read() {{\n        Ok(n) => n,\n        {arm}\n    }}\n}}\n"
        );
        dropped_in_arms(&file(&text)).len()
    };
    assert_eq!(arm("Err(e) => { drop(e); 0 }"), 1);
    assert_eq!(arm("Err(e) => { let _ = e; 0 }"), 1);
    assert_eq!(
        arm("Err(e) => { drop(e); log::debug!(\"unreadable\"); 0 }"),
        0
    );
    assert_eq!(arm("Err(e) => { drop(file); fail(e) }"), 0);
    let closure = |text: &str| dropped_in_closures(&file(text)).len();
    assert_eq!(closure("fn a() { read().map_err(drop)?; }\n"), 1);
    assert_eq!(closure("fn a() { read().map_err(std::mem::drop)?; }\n"), 1);
    assert_eq!(closure("fn a() { read().map_err(|e| Mine::Bad)?; }\n"), 1);
    assert_eq!(closure("fn a() { read().unwrap_or_else(|e| 0); }\n"), 1);
    assert_eq!(
        closure("fn a() { read().unwrap_or_else(|e| { drop(e); 0 }); }\n"),
        1
    );
    assert_eq!(
        closure("fn a() { read().map_err(|e| format!(\"unreadable: {e}\"))?; }\n"),
        0
    );
    assert_eq!(
        closure("fn a() { read().map_err(|e| Mine::Bad(e))?; }\n"),
        0
    );
}

#[test]
fn an_if_let_err_that_drops_its_error_is_found() {
    let found = |text: &str| dropped_in_if_lets(&file(text)).len();
    assert_eq!(found("fn a() { if let Err(_) = save() {} }\n"), 1);
    assert_eq!(found("fn a() { if let Err(_e) = save() { return; } }\n"), 1);
    assert_eq!(found("fn a() { if let Err(e) = save() { return; } }\n"), 1);
    assert_eq!(
        found("fn a() { if ok && let Err(_) = save() { stop(); } }\n"),
        1
    );
    assert_eq!(
        found("fn a() { if let Err(e) = save() { return Err(e); } }\n"),
        0
    );
    assert_eq!(
        found(
            "fn a() {\n    if let Err(e) = save() {\n        log::warn!(\"not saved: {e}\");\n    }\n}\n"
        ),
        0
    );
    assert_eq!(
        found("fn a() { if let Err(Kind::Full) = save() { wait(); } }\n"),
        0
    );
    assert_eq!(found("fn a() { if let Ok(n) = read() { keep(n); } }\n"), 0);
}

#[test]
fn a_rest_arm_beside_ok_is_the_error_dropped() {
    let found = |arms: &str| {
        let text = format!("fn a() -> u8 {{\n    match read() {{\n        {arms}\n    }}\n}}\n");
        dropped_in_arms(&file(&text)).len()
    };
    assert_eq!(found("Ok(n) => n,\n        _ => 0,"), 1);
    assert_eq!(found("Ok(n) if n > 0 => n,\n        _other => 0,"), 1);
    assert_eq!(
        found(
            "Ok(n) => n,\n        _ => {\n            log::warn!(\"unreadable\");\n            0\n        }"
        ),
        0
    );
    assert_eq!(found("Ok(n) => n,\n        Err(e) => fail(e),"), 0);
    assert_eq!(
        found("Ok(1) => 1,\n        Ok(_) => 2,\n        Err(e) => fail(e),"),
        0
    );
    assert_eq!(found("Some(n) => n,\n        _ => 0,"), 0);
}

#[test]
fn a_bare_log_macro_counts_where_the_file_brings_it_in() {
    let arm = "fn a() -> u8 {\n    match read() {\n        Ok(n) => n,\n        Err(_) => {\n            warn!(\"unreadable\");\n            0\n        }\n    }\n}\n";
    let found = |imports: &str| dropped_in_arms(&file(&format!("{imports}{arm}"))).len();
    assert_eq!(found("use log::warn;\n"), 0);
    assert_eq!(found("use log::{debug, warn};\n"), 0);
    assert_eq!(found("use log::*;\n"), 0);
    // Not brought in from `log`: some other `warn!`.
    assert_eq!(found(""), 1);
    assert_eq!(found("use log::error;\n"), 1);
    assert_eq!(found("use mine::warn;\n"), 1);
    // Every level is a log, the quiet ones too.
    let quiet = arm.replace("warn!", "log::trace!");
    assert_eq!(dropped_in_arms(&file(&quiet)).len(), 0);
}

#[test]
fn a_send_is_thrown_away_wherever_it_stands() {
    let found = |text: &str| sends::dropped_sends(&file(text)).len();
    assert_eq!(found("fn a() { std::mem::drop(tx.send(1)); }\n"), 1);
    assert_eq!(found("fn a() { let _sent = tx.send(1); }\n"), 1);
    assert_eq!(found("fn a() { let _: Result<(), E> = tx.send(1); }\n"), 1);
    assert_eq!(found("fn a() { if ready { drop(tx.send(1)) } }\n"), 1);
    assert_eq!(
        found("fn a() { list.iter().for_each(|x| drop(tx.send(*x))); }\n"),
        1
    );
    assert_eq!(found("fn a() { let sent = tx.send(1).ok(); }\n"), 1);
    assert_eq!(found("fn a() { tx.send(1).unwrap_or(()); }\n"), 1);
    assert_eq!(found("fn a() { tx.send(1).unwrap_or_default(); }\n"), 1);
    assert_eq!(found("fn a() { if tx.send(1).is_err() {} }\n"), 1);
    assert_eq!(found("fn a() { tx.send(1).is_err(); }\n"), 1);
    assert_eq!(
        found("fn a() { let sent = tx.send(1); report(sent); }\n"),
        0
    );
    assert_eq!(found("fn a() { if tx.send(1).is_err() { return; } }\n"), 0);
    assert_eq!(found("fn a() { report(tx.send(1)); }\n"), 0);
    assert_eq!(found("fn a() { drop(guard); tx.send(1)?; }\n"), 0);
}
