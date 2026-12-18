//! A block's heading says the branch and the changes git saw in the
//! shell's folder when the command was entered.

use winit::keyboard::NamedKey;

use super::fake_git::{FakeGit, TWO_FILES};
use super::test_app::{RUNNING, TestApp, finished};

/// A prompt the shell draws nothing for: a blank row, then the marks.
const NO_PROMPT: &[u8] = b"\r\n\x1b]133;A\x1b\\\x1b]133;B\x1b\\";

/// The branch and the changes each heading in the focused pane says.
fn headed(t: &mut TestApp) -> Vec<(Option<String>, Option<String>)> {
    let grid = t.app.term.pane_mut().unwrap().terminal.grid_snapshot();
    grid.headings
        .into_iter()
        .map(|heading| (heading.branch, heading.changes))
        .collect()
}

/// Enter `line` at a prompt the shell draws nothing for, and the
/// shell runs it.
fn enter(t: &mut TestApp, line: &str) {
    t.feed(0, NO_PROMPT);
    t.type_text(line);
    t.key(NamedKey::Enter);
    t.feed(0, format!("{line}\r\n").as_bytes());
    t.feed(0, RUNNING);
    t.feed(0, b"done\r\n");
    t.feed(0, &finished(0));
}

/// Entered in a repository on `main` with two files changed, a
/// command's heading says so; one entered in another before git has
/// answered says nothing of git. Wrong build: no heading said
/// anything of git.
#[test]
fn a_command_entered_in_a_repository_is_headed_with_its_branch() {
    let fake = FakeGit::new("heading-git");
    let repo = fake.repository("a", TWO_FILES);
    let Some(mut t) = TestApp::new() else {
        return;
    };
    t.stand_in_git(&fake);
    t.cd(0, &repo);
    t.settle_git();
    enter(&mut t, "make");
    fake.hold();
    t.cd(0, &fake.repository("b", TWO_FILES));
    enter(&mut t, "ls");
    fake.let_go();
    t.feed(0, NO_PROMPT);
    let main = (
        Some("main".to_string()),
        Some("2 · +0 \u{2212}0".to_string()),
    );
    assert_eq!(headed(&mut t), [main, (None, None)]);
}
