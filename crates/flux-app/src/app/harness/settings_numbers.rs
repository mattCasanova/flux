//! Typing a number into a stepper on the settings page: Enter takes
//! it, Esc or a click elsewhere drops it, and a number out of range
//! is refused by name.

use flux_renderer::{Control, RowPart};
use winit::keyboard::NamedKey;

use crate::keys::{Action, KeySpec};
use crate::settings::Setting;

use super::scratch::Scratch;
use super::test_app::TestApp;

/// Rows of the Appearance section.
const TEXT_SIZE: usize = 0;
const LINE_HEIGHT: usize = 2;

impl TestApp {
    /// The settings page open, following a config file in `scratch`.
    fn on_settings(scratch: &Scratch) -> Option<Self> {
        let mut t = Self::watching(scratch)?;
        t.act(Action::OpenSettings);
        Some(t)
    }

    /// What `setting`'s stepper shows.
    fn number(&self, setting: Setting) -> String {
        let config = self.app.settings_config();
        match setting.control(&config, "", &self.app.prefs.theme, None) {
            Control::Stepper(shown) => shown,
            other => panic!("{setting:?} is not a stepper: {other:?}"),
        }
    }

    /// The text being typed into a row, and whether all of it is
    /// selected. `None` when nothing is being typed.
    fn typing(&self) -> Option<(&str, bool)> {
        let state = self.app.settings.as_ref().unwrap();
        state
            .typing
            .as_ref()
            .map(|(_, text)| (text.as_str(), state.all_selected))
    }

    /// Click the number of the stepper on `row`.
    fn click_number(&mut self, row: usize) {
        self.click_setting(row, RowPart::Control);
    }
}

/// From 3 to 1.05 in one go: a click on the number opens it whole,
/// what is typed replaces it, and Enter makes it the line height, in
/// the window and in the file.
#[test]
fn a_typed_number_replaces_the_one_shown_and_enter_takes_it() {
    let scratch = Scratch::new("numbers-typed");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.click_number(LINE_HEIGHT);
    assert_eq!(t.typing(), Some(("1.2", true)), "open, all selected");
    t.type_text("3");
    assert_eq!(t.typing(), Some(("3", false)), "typed over");
    assert_eq!(t.number(Setting::LineHeight), "1.2", "not until Enter");
    t.key(NamedKey::Enter);
    assert_eq!(t.typing(), None);
    assert_eq!(t.number(Setting::LineHeight), "3");
    assert!(TestApp::config_text(&scratch).contains("line_height = 3.0"));

    t.click_number(LINE_HEIGHT);
    t.type_text("1.05");
    t.key(NamedKey::Enter);
    assert_eq!(t.number(Setting::LineHeight), "1.05");
    assert!(TestApp::config_text(&scratch).contains("line_height = 1.05"));
    assert!(!t.notice(), "said: {:?}", t.notice_text());
}

/// The keyboard alone: Enter on the lit row opens the number,
/// Backspace clears a selected number whole, then one digit at a
/// time.
#[test]
fn enter_on_the_lit_row_opens_its_number() {
    let scratch = Scratch::new("numbers-keys");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert_eq!(t.typing(), Some(("14", true)), "text size, the first row");
    t.key(NamedKey::Backspace);
    assert_eq!(t.typing(), Some(("", false)));
    t.type_text("187");
    t.key(NamedKey::Backspace);
    assert_eq!(t.typing(), Some(("18", false)));
    t.key(NamedKey::Enter);
    assert_eq!(t.number(Setting::FontSize), "18");
    // The arrows step from it as before.
    t.key(NamedKey::ArrowRight);
    assert_eq!(t.number(Setting::FontSize), "19");
}

/// Only Enter says a typed number is meant. Esc drops it, and so
/// does a click anywhere else; a click on + steps from the number
/// that was there.
#[test]
fn escape_or_a_click_elsewhere_drops_a_typed_number() {
    let scratch = Scratch::new("numbers-dropped");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.click_number(LINE_HEIGHT);
    t.type_text("3");
    t.key(NamedKey::Escape);
    assert_eq!(t.typing(), None);
    assert!(t.app.term.settings_shown(), "Esc only ends the typing");
    assert_eq!(t.number(Setting::LineHeight), "1.2");

    t.click_number(LINE_HEIGHT);
    t.type_text("3");
    t.click_setting(TEXT_SIZE, RowPart::Body);
    assert_eq!(t.typing(), None);
    assert_eq!(t.number(Setting::LineHeight), "1.2", "a click elsewhere");

    t.click_number(LINE_HEIGHT);
    t.type_text("3");
    t.click_setting(LINE_HEIGHT, RowPart::More);
    assert_eq!(t.typing(), None);
    assert_eq!(t.number(Setting::LineHeight), "1.25", "+ steps from 1.2");
}

/// A number outside the range, or no number at all, changes nothing
/// and the range is named. It is not moved to the nearest end.
#[test]
fn a_number_out_of_range_is_refused_and_the_range_named() {
    let scratch = Scratch::new("numbers-refused");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    let before = TestApp::config_text(&scratch);
    for (row, typed, said) in [
        (LINE_HEIGHT, "9", "not changed — line height is 0.5 to 4"),
        (LINE_HEIGHT, "0.4", "not changed — line height is 0.5 to 4"),
        (LINE_HEIGHT, ".", "not changed — line height is 0.5 to 4"),
        (TEXT_SIZE, "500", "not changed — text size is 4 to 200"),
    ] {
        t.click_number(row);
        t.type_text(typed);
        t.key(NamedKey::Enter);
        assert_eq!(t.typing(), None, "{typed}");
        assert_eq!(t.notice_text(), said, "{typed}");
        assert_eq!(t.number(Setting::LineHeight), "1.2", "{typed}");
        assert_eq!(t.number(Setting::FontSize), "14", "{typed}");
    }
    // Nothing typed at all: the same refusal.
    t.click_number(LINE_HEIGHT);
    t.key(NamedKey::Backspace);
    t.key(NamedKey::Enter);
    assert_eq!(t.number(Setting::LineHeight), "1.2");
    assert_eq!(TestApp::config_text(&scratch), before, "nothing written");
}

/// A number takes digits and one point, and two digits after it.
#[test]
fn a_number_takes_digits_and_one_point_only() {
    let scratch = Scratch::new("numbers-digits");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.click_number(LINE_HEIGHT);
    t.type_text("x1,.2.5-79 e");
    assert_eq!(t.typing(), Some(("1.25", false)));
    t.key(NamedKey::Enter);
    assert_eq!(t.number(Setting::LineHeight), "1.25");
    assert!(t.written(0).is_empty(), "nothing reached the shell");
}

/// A typed number need not sit on the step, and + and − step from
/// where it is.
#[test]
fn a_number_off_the_step_is_kept_and_stepped_from() {
    let scratch = Scratch::new("numbers-off-step");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.click_number(LINE_HEIGHT);
    t.type_text("1.01");
    t.key(NamedKey::Enter);
    assert_eq!(t.number(Setting::LineHeight), "1.01", "kept as typed");
    t.click_setting(LINE_HEIGHT, RowPart::More);
    assert_eq!(t.number(Setting::LineHeight), "1.06");
    t.click_setting(LINE_HEIGHT, RowPart::Less);
    t.click_setting(LINE_HEIGHT, RowPart::Less);
    assert_eq!(t.number(Setting::LineHeight), "0.96");
    assert!(TestApp::config_text(&scratch).contains("line_height = 0.96"));
}

/// Both ends of the line height are taken and drawn: the pane has
/// more rows at 0.5 than at 4, the steppers stop there, and a frame
/// is drawn at each.
#[test]
fn the_line_height_goes_from_a_half_to_four() {
    let scratch = Scratch::new("numbers-ends");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    let mut rows_at = |typed: &str, past: RowPart| {
        t.click_number(LINE_HEIGHT);
        t.type_text(typed);
        t.key(NamedKey::Enter);
        t.click_setting(LINE_HEIGHT, past);
        assert_eq!(t.number(Setting::LineHeight), typed, "the end of the range");
        assert!(!t.notice(), "said: {:?}", t.notice_text());
        // The shell's pane is fitted when its tab is in front.
        t.act(Action::Group1);
        t.app.update_display();
        t.app.view.renderer.as_mut().unwrap().capture().unwrap();
        let shell = &t.app.term.mux.focused_pane().unwrap().terminal;
        let size = (shell.rows(), shell.cols());
        t.act(Action::OpenSettings);
        size
    };
    let (tight, cols) = rows_at("0.5", RowPart::Less);
    let (loose, cols_loose) = rows_at("4", RowPart::More);
    assert_eq!(cols, cols_loose, "line height does not change the width");
    assert!(
        tight >= loose * 7,
        "{tight} rows at 0.5 and {loose} at 4: eight times the height apart"
    );
}

/// A typed number may go as far as the config file takes, past
/// where + and − stop. From there − steps back one at a time, and +
/// does nothing and says why, once.
#[test]
fn a_number_typed_past_the_buttons_is_kept_and_stepped_back_from() {
    let scratch = Scratch::new("numbers-past");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.stop_clock();
    t.click_number(TEXT_SIZE);
    t.type_text("60");
    t.key(NamedKey::Enter);
    assert_eq!(t.number(Setting::FontSize), "60", "the file takes 4 to 200");
    assert!(TestApp::config_text(&scratch).contains("size = 60.0"));
    assert!(!t.notice(), "said: {:?}", t.notice_text());

    t.click_setting(TEXT_SIZE, RowPart::More);
    assert_eq!(t.number(Setting::FontSize), "60", "+ does not go on");
    assert_eq!(t.notice_text(), "text size is above 48, where + stops");
    // Pressed again while it says so: not said afresh.
    let said = t.app.notices.passing_since();
    t.app.clock_ahead += std::time::Duration::from_secs(1);
    t.click_setting(TEXT_SIZE, RowPart::More);
    assert_eq!(t.app.notices.passing_since(), said, "said once");

    t.click_setting(TEXT_SIZE, RowPart::Less);
    assert_eq!(
        t.number(Setting::FontSize),
        "59",
        "one step, not a jump to 48"
    );
}

/// The scrollback's own row: none at all, and the most the file
/// takes, are both typed and kept.
#[test]
fn the_scrollback_is_typed_from_none_to_ten_million() {
    let scratch = Scratch::new("numbers-scrollback");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.click_section(3);
    for (typed, in_file) in [("10000000", "lines = 10000000"), ("0", "lines = 0")] {
        t.click_number(1);
        t.type_text(typed);
        t.key(NamedKey::Enter);
        assert_eq!(t.number(Setting::ScrollbackLines), typed);
        assert!(TestApp::config_text(&scratch).contains(in_file), "{typed}");
        assert!(!t.notice(), "said: {:?}", t.notice_text());
    }
    t.click_number(1);
    t.type_text("10000001");
    t.key(NamedKey::Enter);
    assert_eq!(t.notice_text(), "not changed — scrollback is 0 to 10000000");
    assert_eq!(t.number(Setting::ScrollbackLines), "0");
}

/// With one group the keys that step to the next or previous group
/// have nowhere to go, and change nothing: on the settings page a
/// number half typed is still there and still being typed, as before
/// those keys were bound.
#[test]
fn with_one_group_a_group_step_keeps_a_number_half_typed() {
    let scratch = Scratch::new("numbers-group-step");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.click_number(LINE_HEIGHT);
    t.type_text("2");
    for step in [Action::NextGroup, Action::PrevGroup] {
        t.act(step);
        assert!(t.app.term.settings_shown(), "{step:?} left the page");
        assert_eq!(t.typing(), Some(("2", false)), "{step:?}");
    }
    t.type_text(".5");
    t.key(NamedKey::Enter);
    assert_eq!(t.number(Setting::LineHeight), "2.5");
}

/// With the settings page in front, a move of the tab up or down has
/// no tab to move (the page is not one): the key goes on to the page,
/// which does with it what it does with the key alone, Up and Down on
/// macOS, Page Up and Page Down on Linux: the focus steps over the
/// rows. With one group or with two.
#[test]
fn a_move_key_on_the_settings_page_steps_the_focus() {
    for groups in [1, 2] {
        let scratch = Scratch::new(&format!("numbers-move-{groups}"));
        let Some(mut t) = TestApp::watching(&scratch) else {
            return;
        };
        for _ in 1..groups {
            t.act(Action::NewGroup);
        }
        t.act(Action::OpenSettings);
        t.key(NamedKey::ArrowDown);
        let tabs = t.group_tabs();
        let focus = |t: &TestApp| t.app.settings.as_ref().unwrap().focus;
        let start = focus(&t);
        t.act(Action::MoveTabDown);
        let stepped = focus(&t);
        assert_ne!(stepped, start, "{groups} groups");
        t.act(Action::MoveTabUp);
        assert_eq!(focus(&t), start, "{groups} groups");
        let chord = t.app.prefs.keymap.chord_for(Action::MoveTabDown);
        let Some(KeySpec::Named(down)) = chord.map(|chord| chord.key.clone()) else {
            panic!("the move down is not bound to a named key: {chord:?}");
        };
        t.key(down);
        assert_eq!(focus(&t), stepped, "{down:?} alone, {groups} groups");
        assert!(t.app.term.settings_shown());
        assert_eq!(t.group_tabs(), tabs, "nothing moved");
    }
}

/// The settings page in front: Rename tab does nothing, as the page
/// has no name to give. Rename group ends a number being typed as
/// leaving the page does (a number is not taken but by Enter), and
/// opens the field for the group of the shell behind the page: the
/// field has the keys before the page. Fails on the page still
/// typing, or keys that reach it.
#[test]
fn on_the_settings_page_rename_group_ends_a_typed_number_as_leaving_does() {
    let scratch = Scratch::new("numbers-naming");
    let Some(mut t) = TestApp::on_settings(&scratch) else {
        return;
    };
    t.rename(Action::RenameTab);
    assert!(!t.app.sidebar.is_naming(), "the page has no name to give");
    t.click_number(LINE_HEIGHT);
    t.type_text("3");
    t.rename(Action::RenameGroup);
    assert_eq!(t.typing(), None);
    assert_eq!(t.number(Setting::LineHeight), "1.2", "not taken");
    t.type_text("x");
    t.key(NamedKey::Enter);
    assert_eq!(t.typing(), None, "the keys were the field's");
    assert_eq!(t.group_names(), [Some("x".into())]);
    assert!(t.app.term.settings_shown());
}
