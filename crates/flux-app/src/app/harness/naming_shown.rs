//! Which name is shown: the person's name first, in the row, the
//! window's title, a close's question and the quit list; the
//! program's title moves to the second line.

use std::path::Path;

use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::scratch::Scratch;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// The tab in front named "api", in the folder "web", with a command
/// running that has given itself the title "Plan audit".
fn api_running_plan_audit() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.cd(0, Path::new("/flux-test/web"));
    t.name_by(Action::RenameTab, "api");
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b]7501;state=working:title=UGxhbiBhdWRpdA==\x07");
    Some(t)
}

/// The first line and the second of the first tab's row, as drawn.
fn row(t: &TestApp) -> (String, String) {
    let entry = t.drawn_entries()[0].clone();
    (entry.title, entry.subtitle)
}

/// A named tab whose program gives a title: the row's first line is
/// the name, its second the program's title. With no program's title
/// (back at the prompt) the second line is the folder. Unnamed, the
/// program's title leads again. Fails on the program's title winning,
/// or on a second line that says the name again.
#[test]
fn a_named_tab_keeps_its_name_over_the_programs_title() {
    let Some(mut t) = api_running_plan_audit() else {
        return;
    };
    assert_eq!(row(&t), ("api".into(), "Plan audit".into()));
    assert_eq!(t.app.window_title(), "api");

    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(row(&t), ("api".into(), "web".into()));

    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b]7501;state=working:title=UGxhbiBhdWRpdA==\x07");
    t.rename(Action::RenameTab);
    t.rub_out(3);
    t.key(NamedKey::Enter);
    assert_eq!(row(&t), ("Plan audit".into(), "web".into()));
    assert_eq!(t.app.window_title(), "Plan audit");
}

/// A close's question and the quit list call a named tab by its
/// name, as its row does. Fails on the program's title or the folder
/// there.
#[test]
fn a_close_and_the_quit_list_call_a_tab_by_its_name() {
    let Some(mut t) = api_running_plan_audit() else {
        return;
    };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.act(Action::PrevTab);
    t.act(Action::CloseTab);
    assert_eq!(
        t.notice_text(),
        "a command is still running — press again to close \"api\""
    );
    let running = t.app.running_commands();
    assert_eq!(running.len(), 1);
    assert!(running[0].ends_with(" — api"), "{running:?}");
}

/// A session file refused for a bad name says on screen which tab or
/// group holds it, counted from 1 as the sidebar counts them, and is
/// set aside. Fails on a notice with the cause alone, or counted from
/// 0.
#[test]
fn a_file_refused_for_a_bad_name_says_which_tab_or_group() {
    for (action, name, which) in [
        (Action::RenameTab, "api", "tab 2"),
        (Action::RenameGroup, "sites", "group 2"),
    ] {
        let scratch = Scratch::new(&format!("bad-{name}"));
        let Some(mut t) = TestApp::launch(&scratch) else {
            return;
        };
        t.act(Action::NewGroup);
        t.name_by(action, name);
        t.settle();
        t.quit();
        let saved = scratch
            .saved()
            .replace(&format!("name = \"{name}\""), "name = \" \"");
        std::fs::write(scratch.file(), saved).unwrap();
        let again = TestApp::launch(&scratch).unwrap();
        assert_eq!(
            again.notice_text(),
            format!(
                "last session not restored (kept as last.toml.bad): {which}: the name is blank"
            )
        );
        assert!(scratch.has("last.toml.bad"));
    }
}
