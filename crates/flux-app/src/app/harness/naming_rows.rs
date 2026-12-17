//! The row a name is typed in: which row holds the field, what is
//! shown for it (a hidden sidebar, a rail, one group's row), what
//! gives way to it, and what ends it when the row goes or the config
//! file takes it from sight.

use flux_renderer::SidebarRow;
use flux_testlog::logged;
use winit::keyboard::NamedKey;

use crate::app::PopupState;
use crate::keys::Action;

use super::divider_drag::along;
use super::scratch::{Scratch, shipped_config_with};
use super::shared::split_app;
use super::test_app::{PROMPT, TestApp};

impl TestApp {
    /// The row the field is drawn in, which must be a group's: its
    /// place among the rows drawn.
    fn field_on_a_group_row(&self) -> usize {
        let (list, ..) = self.app.sidebar.last_drawn.clone().unwrap();
        let row = self.name_field().expect("a name field").row;
        assert!(
            matches!(list.rows[row], SidebarRow::Group(_)),
            "row {row} of {list:?}"
        );
        assert!(self.app.rows_kept_are_rows_drawn());
        row
    }

    /// How wide the sidebar is drawn now, in whole pixels.
    fn drawn_px(&self) -> u32 {
        flux_types::num::u32_from_f32(self.app.sidebar_drawn_px(self.app.now()))
    }
}

/// On the rail, with the pointer over a pane, the panel opens for the
/// naming and its field is drawn once the words are; it closes again
/// when the naming ends. Fails on a field typed blind in a closed
/// rail.
#[test]
fn on_the_rail_the_panel_is_held_open_while_a_name_is_typed() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SidebarRail);
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.settle_rail();
    let rail = t.drawn_px();
    t.rename(Action::RenameTab);
    t.settle_rail();
    let full = t.app.prefs.config.sidebar.width * t.app.view.screen.scale;
    assert_eq!(t.drawn_px(), flux_types::num::u32_from_f32(full));
    assert!(t.name_field().is_some(), "drawn on the open panel");
    t.key(NamedKey::Enter);
    t.settle_rail();
    assert_eq!(t.drawn_px(), rail);
}

/// A hidden sidebar is shown for the naming, and hidden again when it
/// ends, by Enter or by Esc. Fails on a field typed in a sidebar not
/// shown, or one left shown.
#[test]
fn a_hidden_sidebar_is_shown_for_the_naming_and_hidden_after() {
    for end in [NamedKey::Enter, NamedKey::Escape] {
        let Some(mut t) = TestApp::new() else { return };
        t.act(Action::ToggleSidebar);
        t.rename(Action::RenameTab);
        assert!(t.app.sidebar.visible, "{end:?}");
        assert!(t.name_field().is_some(), "{end:?}");
        t.key(end);
        assert!(!t.app.sidebar.visible, "{end:?}");
    }
}

/// The config file, saved while a name is typed, hides the sidebar or
/// makes it a rail: the field goes out of sight, so the naming ends
/// and nothing is stored, as when a field goes out of sight any other
/// way. No field is drawn, once the rail has had time to open, and
/// the keys after go to the prompt. Fails on a field left with the
/// keys, unseen.
#[test]
fn a_config_that_takes_the_field_from_sight_ends_the_naming() {
    let changes = [
        ("visible = true", "visible = false"),
        ("rail = false", "rail = true"),
    ];
    for (n, (find, to)) in changes.into_iter().enumerate() {
        let scratch = Scratch::new(&format!("naming-unseen-{n}"));
        let Some(mut t) = TestApp::watching(&scratch) else {
            return;
        };
        t.rename(Action::RenameTab);
        t.type_text("x");
        t.save_config(&scratch, find, to);
        t.settle_rail();
        assert_eq!(t.name_field(), None, "{to}");
        t.type_text("ls");
        assert_eq!(
            (t.input(), t.tab_names()),
            ("ls".into(), vec![None]),
            "{to}"
        );
    }
}

/// The config says the sidebar is hidden, and it is shown for the
/// naming; the file is then saved saying it is shown. When the naming
/// ends the sidebar stays, as the file now says, its row showing the
/// name, and the keys after go to the prompt. Fails on a sidebar
/// hidden behind the file's back.
#[test]
fn a_config_that_shows_the_sidebar_keeps_it_after_the_naming() {
    let scratch = Scratch::new("naming-shown-by-config");
    let text = shipped_config_with("visible = true", "visible = false");
    let Some(mut t) = TestApp::watching_config(&scratch, &text) else {
        return;
    };
    t.rename(Action::RenameTab);
    t.type_text("x");
    t.save_config(&scratch, "visible = false", "visible = true");
    t.key(NamedKey::Enter);
    assert!(t.app.sidebar.visible, "as the file says");
    assert_eq!(t.drawn_entries()[0].title, "x");
    t.type_text("ls");
    assert_eq!(t.input(), "ls");
}

/// One group with no name has no row; while it is named it has its
/// row, the box and all, and the field is on that row; Esc, and the
/// rows are as before; Enter with a name, and the row stays. With
/// three groups the field is on the open group's own row, not on one
/// of its tabs'. The rows kept agree with the rows drawn throughout.
/// Fails on the field on a tab's row, or rows kept and drawn apart.
#[test]
fn one_unnamed_group_gets_a_row_while_it_is_named() {
    let Some(mut t) = TestApp::new() else { return };
    t.rename(Action::RenameGroup);
    assert_eq!(t.field_on_a_group_row(), 0);
    let (list, ..) = t.app.sidebar.last_drawn.clone().unwrap();
    assert_eq!(list.open_box, Some(0..2));
    t.key(NamedKey::Escape);
    assert_eq!(t.drawn_entries().len(), 1, "a tab's row alone");
    assert!(t.app.rows_kept_are_rows_drawn());
    t.name_by(Action::RenameGroup, "flux");
    let (list, ..) = t.app.sidebar.last_drawn.clone().unwrap();
    assert!(matches!(&list.rows[0], SidebarRow::Group(g) if g.name == "flux"));
    assert!(t.app.rows_kept_are_rows_drawn());

    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewGroup);
    t.act(Action::NewGroup);
    t.act(Action::Group2);
    t.rename(Action::RenameGroup);
    assert_eq!(t.field_on_a_group_row(), 1, "the second group's row");
}

/// The shell of the tab being named exits: the field is gone and
/// nothing is stored, and that is no mistake (nothing is logged as
/// an error). Another tab's shell exits: the field stays, and Enter
/// names the right tab though its place moved. Fails on a name held
/// by place, or a naming of a tab gone ended only as a mistake (a
/// field with no row).
#[test]
fn what_is_named_is_held_by_id_and_its_going_ends_the_naming() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.rename(Action::RenameTab);
    t.type_text("gone");
    let ((), log) = logged(|| t.exit(1));
    assert_eq!(
        flux_testlog::at(&log, log::Level::Error),
        Vec::<&str>::new()
    );
    assert!(!t.app.sidebar.is_naming());
    assert_eq!(t.tab_names(), [None]);

    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    t.rename(Action::RenameTab);
    t.type_text("moved");
    t.exit(0);
    assert_eq!(t.name_field().map(|field| field.row), Some(0), "moved up");
    t.key(NamedKey::Enter);
    assert_eq!(t.tab_names(), [Some("moved".into())]);
}

/// The tab on screen has its row past the window's foot, where no row
/// is drawn: no field opens there to be typed into blind, and the log
/// says why. Fails on a naming left open out of sight.
#[test]
fn a_row_past_the_foot_is_not_named() {
    let Some(mut t) = TestApp::new() else { return };
    while t
        .app
        .view
        .renderer
        .as_ref()
        .unwrap()
        .sidebar_row_rect(t.current_tab())
        .is_some()
    {
        t.act(Action::NewTab);
    }
    let ((), log) = logged(|| t.rename(Action::RenameTab));
    assert!(!t.app.sidebar.is_naming());
    let said = log.iter().any(|(_, line)| line.contains("past the foot"));
    assert!(said, "{log:?}");
}

/// What the field opens over gives way to it: a held divider is let go
/// (and its release eaten), and the find bar closes. Fails on a drag
/// that goes on behind the field, or a find bar left with no keys.
#[test]
fn a_held_divider_and_the_find_bar_give_way_to_the_field() {
    let Some(mut t) = split_app() else { return };
    let press = t.take_gap(0);
    let gap = t.gap(0);
    t.rename(Action::RenameTab);
    assert!(!t.held() && t.app.sidebar.is_naming());
    t.move_to_point(along(press, crate::mux::SplitAxis::Horizontal, 80.0));
    assert_eq!(t.gap(0), gap, "the divider stays where it was let go");
    t.mouse_up();
    t.key(NamedKey::Escape);

    t.act(Action::Find);
    t.rename(Action::RenameTab);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(t.app.sidebar.is_naming());
}

/// A press held in a program that took the mouse when the field opens:
/// the program is sent its release then, as when an overlay opens,
/// and the drag is over. Fails on a drag left in hand behind the
/// field.
#[test]
fn a_press_held_in_a_program_is_let_go_when_the_field_opens() {
    let Some((mut t, press)) = TestApp::with_a_press_sent() else {
        return;
    };
    t.rename(Action::RenameTab);
    let release = press.replace('M', "m");
    assert_eq!(t.written(0), format!("{press}{release}"));
    assert_eq!(t.app.mouse.drag(), crate::app::mouse::Drag::None);
}
