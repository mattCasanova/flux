//! The changes column wired: it shows the repository of the shell in
//! front, file by file with each diff, and its keys, the wheel and the
//! scroll actions act on it. Each test stands in a fake git.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use flux_renderer::{ChangesView, ColumnRow, LineKind};
use log::Level;
use winit::event::MouseScrollDelta;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::links::Open;
use crate::cards::COLUMN_KEYS;
use crate::keys::{Action, Chord, KeySpec, Keymap};

use super::fake_git::{FakeGit, ROOM, TWO_FILES};
use super::test_app::TestApp;

/// What git prints of `a.txt`, its second line changed.
const A_PATCH: &str = "diff --git a/a.txt b/a.txt\n\
index 4cb29ea..ddc897f 100644\n\
--- a/a.txt\n\
+++ b/a.txt\n\
@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n";

/// What git prints of `new.txt`, which it does not track.
const NEW_PATCH: &str = "diff --git a/./new.txt b/./new.txt\n\
new file mode 100644\n\
index 0000000..ce01362\n\
--- /dev/null\n\
+++ b/./new.txt\n\
@@ -0,0 +1 @@\n+hello\n";

/// A line of a diff as the column shows it.
type Shown = (LineKind, Option<usize>, Option<usize>, String);

impl TestApp {
    /// Ask the diffs the column wants and take git's answers, as the
    /// loop does after each batch, until nothing more comes.
    fn settle_column(&mut self) {
        loop {
            let now = self.app.now();
            self.app.run_timers(now);
            assert!(self.app.git.wait_idle(ROOM), "git did not answer");
            if !self.app.take_git_news() {
                return;
            }
        }
    }

    /// What the column shows now.
    fn shows(&mut self) -> ChangesView {
        self.app.column_shows().expect("a column is open")
    }

    /// Collect what the column hands the desktop to open.
    fn catch_column_opens(&mut self) -> Arc<Mutex<Vec<Open>>> {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let sink = opened.clone();
        self.app.desktop.opener = Arc::new(move |what| {
            sink.lock().unwrap().push(what.clone());
            Ok(())
        });
        opened
    }

    /// The middle of the column.
    fn on_column(&self) -> (f64, f64) {
        let tab = self.app.term.mux.focused_tab().unwrap();
        let rect = tab.surfaces()[0].viewport();
        (
            f64::from(rect.x + rect.width / 2.0),
            f64::from(rect.y + rect.height / 2.0),
        )
    }
}

/// The path of each card's header, and whether it is folded and
/// selected.
fn headers(view: &ChangesView) -> Vec<(String, bool, bool)> {
    view.rows
        .iter()
        .filter_map(|row| match row {
            ColumnRow::Header {
                path,
                collapsed,
                selected,
                ..
            } => Some((path.clone(), *collapsed, *selected)),
            _ => None,
        })
        .collect()
}

/// The path of the selected card.
fn selected(view: &ChangesView) -> Option<String> {
    headers(view)
        .into_iter()
        .find(|(_, _, selected)| *selected)
        .map(|(path, _, _)| path)
}

/// Every line of the diffs on screen.
fn lines(view: &ChangesView) -> Vec<Shown> {
    view.rows
        .iter()
        .filter_map(|row| match row {
            ColumnRow::Line {
                kind,
                old,
                new,
                text,
                ..
            } => Some((*kind, *old, *new, text.clone())),
            _ => None,
        })
        .collect()
}

/// `TWO_FILES`' repository, each file's diff canned.
fn two_files(fake: &FakeGit) -> PathBuf {
    let a = fake.repository("a", TWO_FILES);
    fake.patch(&a, "a.txt", A_PATCH);
    fake.patch(&a, "new.txt", NEW_PATCH);
    a
}

/// An app whose shell is in `folder`, git's answers taken, and the
/// column open with what it asked answered.
fn column_in(fake: &FakeGit, folder: &Path) -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.stand_in_git(fake);
    t.cd(0, folder);
    t.settle_git();
    t.act(Action::ShowChanges);
    t.settle_column();
    Some(t)
}

#[test]
fn the_column_shows_the_repositorys_changes() {
    let fake = FakeGit::new("column-shows");
    let a = two_files(&fake);
    let Some(mut t) = column_in(&fake, &a) else {
        return;
    };
    let view = t.shows();
    assert_eq!(view.note, None, "{view:?}");
    let paths: Vec<String> = headers(&view).into_iter().map(|(path, ..)| path).collect();
    assert_eq!(paths, ["a.txt", "new.txt"]);
    let lines = lines(&view);
    let want: [Shown; 5] = [
        (LineKind::Context, Some(1), Some(1), "one".into()),
        (LineKind::Removed, Some(2), None, "two".into()),
        (LineKind::Added, None, Some(2), "TWO".into()),
        (LineKind::Context, Some(3), Some(3), "three".into()),
        (LineKind::Added, None, Some(1), "hello".into()),
    ];
    assert_eq!(lines, want);
}

/// j and k move the selection, Space folds the selected card, and
/// none of the column's keys reaches the shell beside it.
#[test]
fn column_keys_move_fold_and_send_the_shell_no_byte() {
    let fake = FakeGit::new("column-keys");
    let a = two_files(&fake);
    let Some(mut t) = column_in(&fake, &a) else {
        return;
    };
    let _opens = t.catch_column_opens();
    let written = t.written(0);
    assert_eq!(selected(&t.shows()).as_deref(), Some("a.txt"));
    t.type_text("j");
    assert_eq!(selected(&t.shows()).as_deref(), Some("new.txt"));
    t.type_text("k");
    assert_eq!(selected(&t.shows()).as_deref(), Some("a.txt"));
    t.key(NamedKey::Space);
    let view = t.shows();
    assert_eq!(headers(&view)[0], ("a.txt".into(), true, true));
    assert!(!lines(&view).iter().any(|line| line.3 == "TWO"), "folded");
    for key in ["j", "k", "o", "c", "r"] {
        t.type_text(key);
    }
    for key in [
        NamedKey::ArrowDown,
        NamedKey::ArrowUp,
        NamedKey::ArrowLeft,
        NamedKey::ArrowRight,
        NamedKey::Home,
        NamedKey::End,
        NamedKey::Enter,
    ] {
        t.key(key);
    }
    t.settle_column();
    assert!(
        t.app.surface_in_focus().is_some(),
        "the column kept the focus"
    );
    assert_eq!(t.written(0), written, "the shell heard a key");
}

#[test]
fn enter_opens_the_file_and_c_copies_its_full_path() {
    let fake = FakeGit::new("column-open");
    let a = two_files(&fake);
    std::fs::write(a.join("a.txt"), "one\nTWO\nthree\n").unwrap();
    let Some(mut t) = column_in(&fake, &a) else {
        return;
    };
    let full = a.canonicalize().unwrap().join("a.txt");
    let opened = t.catch_column_opens();
    t.key(NamedKey::Enter);
    assert_eq!(*opened.lock().unwrap(), [Open::File(full.clone())]);
    t.type_text("c");
    assert_eq!(t.copied().last(), Some(&full.display().to_string()));
}

/// `new.txt` is listed, and not on disk: Enter opens nothing and says
/// so.
#[test]
fn a_file_not_on_disk_is_not_opened() {
    let fake = FakeGit::new("column-gone");
    let a = two_files(&fake);
    let Some(mut t) = column_in(&fake, &a) else {
        return;
    };
    let opened = t.catch_column_opens();
    t.type_text("j");
    t.key(NamedKey::Enter);
    assert!(opened.lock().unwrap().is_empty());
    let notice = t.notice_text();
    assert!(notice.contains("not on disk"), "{notice}");
}

#[test]
fn escape_gives_the_shell_the_focus_and_leaves_the_column() {
    let fake = FakeGit::new("column-escape");
    let a = two_files(&fake);
    let Some(mut t) = column_in(&fake, &a) else {
        return;
    };
    let shell = t.app.term.mux.focused_tab().unwrap().root.panes()[0].id;
    t.key(NamedKey::Escape);
    assert_eq!(t.app.surface_in_focus(), None);
    assert_eq!(
        t.app.term.mux.focused_pane().map(|pane| pane.id),
        Some(shell)
    );
    assert_eq!(t.app.term.mux.focused_tab().unwrap().surfaces().len(), 1);
}

/// The column closes while its diffs are asked: the hub forgets them,
/// and no answer comes for a column that is gone.
#[test]
fn closing_the_column_forgets_what_it_asked() {
    let fake = FakeGit::new("column-close");
    let a = two_files(&fake);
    let Some(mut t) = TestApp::new() else { return };
    t.stand_in_git(&fake);
    t.cd(0, &a);
    t.settle_git();
    fake.hold();
    t.act(Action::ShowChanges);
    let now = t.app.now();
    t.app.run_timers(now);
    assert!(
        headers(&t.shows()).len() == 2,
        "the cards came from what the hub held"
    );
    t.act(Action::ShowChanges);
    let ((), log) = flux_testlog::logged(|| {
        let now = t.app.now();
        t.app.run_timers(now);
        fake.let_go();
        t.settle_git();
    });
    let loud: Vec<_> = log
        .iter()
        .filter(|(level, _)| *level <= Level::Warn)
        .collect();
    assert!(loud.is_empty(), "{loud:?}");
    assert!(t.app.column_shows().is_none(), "the column closed");
}

/// Forty new files: more rows than fit. The wheel and Page Down scroll
/// the column.
#[test]
fn the_wheel_and_page_down_scroll_the_column() {
    let fake = FakeGit::new("column-scroll");
    let mut status =
        String::from("# branch.oid 0123456789abcdef0123456789abcdef01234567\0# branch.head main\0");
    for n in 0..40 {
        status.push_str("? f");
        status.push_str(&n.to_string());
        status.push_str(".txt\0");
    }
    let a = fake.repository("a", &status);
    let Some(mut t) = column_in(&fake, &a) else {
        return;
    };
    let view = t.shows();
    assert!(view.content_rows > view.rows.len(), "{view:?}");
    assert_eq!(view.scroll_row, 0);
    let (x, y) = t.on_column();
    t.move_to(x, y);
    t.app.on_mouse_wheel(MouseScrollDelta::LineDelta(0.0, -3.0));
    assert_eq!(t.shows().scroll_row, 3);
    t.act(Action::ScrollPageDown);
    let paged = t.shows().scroll_row;
    assert!(paged > 3, "{paged}");
    t.act(Action::ScrollLineUp);
    assert_eq!(t.shows().scroll_row, paged - 1);
}

#[test]
fn a_folder_in_no_repository_says_so() {
    let fake = FakeGit::new("column-plain");
    let plain = fake.plain("p");
    let Some(mut t) = column_in(&fake, &plain) else {
        return;
    };
    let view = t.shows();
    let note = view.note.expect("a note");
    assert!(note.contains("repository"), "{note}");
    assert!(view.rows.is_empty());
}

#[test]
fn the_column_follows_a_cd_into_another_repository() {
    let fake = FakeGit::new("column-cd");
    let a = two_files(&fake);
    let b = fake.repository(
        "b",
        "# branch.oid 0123456789abcdef0123456789abcdef01234567\0# branch.head main\0? other.txt\0",
    );
    let Some(mut t) = column_in(&fake, &a) else {
        return;
    };
    t.cd(0, &b);
    t.settle_column();
    let paths: Vec<String> = headers(&t.shows())
        .into_iter()
        .map(|(path, ..)| path)
        .collect();
    assert_eq!(paths, ["other.txt"]);
}

/// A plain `j` or Esc bound to an action would never reach the column.
#[test]
fn no_default_chord_is_a_bare_column_key() {
    let keymap = Keymap::defaults_for(true);
    for (name, _, _) in COLUMN_KEYS {
        let chord = Chord::parse(name).unwrap();
        let key = match chord.key {
            KeySpec::Char(' ') => Key::Named(NamedKey::Space),
            KeySpec::Char(c) => Key::Character(c.to_string().as_str().into()),
            KeySpec::Named(named) => Key::Named(named),
        };
        let action = keymap.action_for(&key, &key, ModifiersState::empty());
        assert_eq!(action, None, "{name} is bound");
    }
}
