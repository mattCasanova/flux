//! Keys, presses and the wheel on the settings page, and typing a
//! value into a row.

use flux_renderer::{NoticeTone, PageHit, RowPart};
use flux_types::num;
use flux_types::{Key, NamedKey};

use super::super::{App, KeyInput};
use crate::settings::{Outcome, Setting, Value};

/// The most characters a typed setting may hold.
const TYPED_MOST: usize = 100;

/// How typing into a row ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Typed {
    /// Enter: what was typed is the value.
    Taken,
    /// Esc: it is not.
    Dropped,
    /// A click elsewhere, or another tab came to the front.
    Left,
}

impl App {
    // ---- the mouse ----

    /// The pointer moved while the page is shown. True if it is over
    /// the page (and so over nothing else).
    pub(crate) fn handle_settings_pointer(&mut self) -> bool {
        let over = self.settings_under_pointer() != PageHit::Outside;
        // Cheap enough to redraw on every move: a page is a few dozen
        // rectangles, and the hover mark must follow the pointer.
        self.refresh_settings();
        self.view.request_redraw();
        over
    }

    /// A mouse press while the page is shown. True if the page took
    /// it; false if it fell outside (the sidebar, the titlebar).
    pub(crate) fn handle_settings_press(&mut self, button: flux_types::Button) -> bool {
        let hit = self.settings_under_pointer();
        if hit == PageHit::Outside {
            return false;
        }
        // The press belongs to the page whatever it lands on; its
        // release must not reach the pane underneath.
        self.mouse.swallow_release = true;
        if button != flux_types::Button::Left {
            return true;
        }
        match hit {
            PageHit::Outside | PageHit::Page => self.stop_typing_a_setting(Typed::Left),
            PageHit::Section(index) => {
                self.stop_typing_a_setting(Typed::Left);
                if let Some(state) = &mut self.settings {
                    state.show_section(index);
                }
            }
            PageHit::Row(row, part) => {
                self.stop_typing_a_setting(Typed::Left);
                if let Some(state) = &mut self.settings {
                    state.focus = Some(row);
                }
                self.press_setting(row, part);
            }
        }
        self.refresh_settings();
        self.view.request_redraw();
        true
    }

    /// The wheel over the page scrolls its rows.
    pub(crate) fn handle_settings_wheel(&mut self, delta: flux_types::Wheel) -> bool {
        if self.settings_under_pointer() == PageHit::Outside {
            return false;
        }
        let row_px = 56.0 * self.ui_scale();
        self.mouse.scroll_accum += match delta {
            flux_types::Wheel::Lines(_, y) => y,
            flux_types::Wheel::Pixels(position) => num::f32_from_f64(position.y) / row_px,
        };
        let whole = self.mouse.scroll_accum.trunc();
        if whole != 0.0 {
            self.mouse.scroll_accum -= whole;
            let fits = self.settings_rows_fit();
            if let Some(state) = &mut self.settings {
                // Wheel up (positive) shows earlier rows.
                state.scroll(-num::i32_from_f32(whole), fits);
            }
            self.refresh_settings();
            self.view.request_redraw();
        }
        true
    }

    // ---- the keyboard ----

    /// A key while the page is shown and no overlay is over it.
    /// Always consumed: nothing typed here may reach a shell.
    pub(crate) fn handle_settings_key(&mut self, event: &KeyInput) {
        let typing = self
            .settings
            .as_ref()
            .is_some_and(|state| state.typing.is_some());
        if typing {
            return self.type_into_setting(event);
        }

        let fits = self.settings_rows_fit();
        let focus = self.settings.as_ref().and_then(|state| state.focus);
        let sections = crate::settings::sections().len();
        match &event.logical {
            Key::Named(NamedKey::Escape) => return self.leave_settings(),
            Key::Named(NamedKey::ArrowDown) => self.step_settings(1, fits),
            Key::Named(NamedKey::ArrowUp) => self.step_settings(-1, fits),
            Key::Named(NamedKey::PageDown) => self.step_settings(num::i32_from_usize(fits), fits),
            Key::Named(NamedKey::PageUp) => self.step_settings(-num::i32_from_usize(fits), fits),
            Key::Named(NamedKey::Tab) => {
                if let Some(state) = &mut self.settings {
                    let next = if self.modifiers.shift_key() {
                        (state.section + sections - 1) % sections
                    } else {
                        (state.section + 1) % sections
                    };
                    state.show_section(next);
                }
            }
            Key::Named(NamedKey::ArrowRight) => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::More);
                }
            }
            Key::Named(NamedKey::ArrowLeft) => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::Less);
                }
            }
            Key::Named(NamedKey::Enter | NamedKey::Space) => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::Control);
                }
            }
            Key::Character(space) if space.as_str() == " " => {
                if let Some(row) = focus {
                    self.press_setting(row, RowPart::Control);
                }
            }
            Key::Named(_) | Key::Character(_) | Key::Dead(_) | Key::Unidentified => {}
        }
        self.refresh_settings();
        self.view.request_redraw();
    }

    /// A key while a setting's value is being typed: Enter takes
    /// it, Esc drops it, anything else edits it.
    fn type_into_setting(&mut self, event: &KeyInput) {
        match &event.logical {
            Key::Named(NamedKey::Enter) => self.stop_typing_a_setting(Typed::Taken),
            Key::Named(NamedKey::Escape) => self.stop_typing_a_setting(Typed::Dropped),
            Key::Named(NamedKey::Backspace) => {
                if let Some(state) = &mut self.settings {
                    state.rub_out();
                }
            }
            Key::Named(_) | Key::Character(_) | Key::Dead(_) | Key::Unidentified => {
                // Chords are not text.
                let chord = self.modifiers.super_key() || self.modifiers.control_key();
                let printable = event.text.as_deref().unwrap_or("");
                if !chord && let Some(state) = &mut self.settings {
                    state.type_text(printable, TYPED_MOST);
                }
            }
        }
        self.refresh_settings();
        self.view.request_redraw();
    }

    fn step_settings(&mut self, by: i32, fits: usize) {
        if let Some(state) = &mut self.settings {
            state.step(by, fits);
        }
    }

    // ---- changing a setting ----

    /// Press `part` of row `row` of the section on show.
    fn press_setting(&mut self, row: usize, part: RowPart) {
        let Some(state) = &self.settings else {
            return;
        };
        let Some(setting) = state.rows().get(row).copied() else {
            log::error!("a press on settings row {row}, which the section does not have");
            return;
        };
        // The arrow keys ask a toggle for "less" and "more": off, on.
        let shown = self.settings_config();
        let outcome = match (
            setting.pressed(RowPart::Control, &shown, &self.prefs.theme),
            part,
        ) {
            (Outcome::Set(change), RowPart::Less | RowPart::More)
                if matches!(change.value, Value::Bool(_)) =>
            {
                let want = part == RowPart::More;
                if change.value == Value::Bool(want) {
                    Outcome::Set(change)
                } else {
                    Outcome::Nothing
                }
            }
            _ => setting.pressed(part, &shown, &self.prefs.theme),
        };
        match outcome {
            Outcome::Nothing => {}
            Outcome::Refused(why) => self.say_once(why),
            Outcome::Set(change) => self.apply_setting(&change),
            Outcome::Edit(text) => {
                // Only a press on the field itself starts typing.
                if part == RowPart::Control
                    && let Some(state) = &mut self.settings
                {
                    // A number is opened whole, to be typed over.
                    state.all_selected = setting.is_number();
                    state.typing = Some((setting, text));
                }
            }
            Outcome::Run(action) => {
                if part == RowPart::Control {
                    self.run_action(action);
                }
            }
        }
    }

    /// Say why a press did nothing, unless the notice on screen
    /// already says it: a button pressed again and again says it once.
    fn say_once(&mut self, why: String) {
        if self.notice_text(self.now()).as_deref() != Some(why.as_str()) {
            self.flash_notice(why, NoticeTone::Info);
        }
    }

    /// End typing into a row: keep what was typed, or drop it.
    pub(super) fn stop_typing_a_setting(&mut self, how: Typed) {
        let Some((setting, text)) = self.settings.as_mut().and_then(|state| state.typing.take())
        else {
            return;
        };
        let keep = match how {
            Typed::Taken => true,
            Typed::Dropped => false,
            // A name or a color half typed is kept, as leaving a
            // field keeps it anywhere. A number is not: it changes
            // the window at once, and only Enter says it is meant.
            Typed::Left => !setting.is_number(),
        };
        if !keep {
            return;
        }
        let typed = setting.typed(&text).and_then(|change| match &change.value {
            // A font that is not installed would be swapped for some
            // other without a word: refuse it by name instead.
            Value::Text(family)
                if setting == Setting::FontFamily
                    && self
                        .view
                        .renderer
                        .as_mut()
                        .is_some_and(|renderer| !renderer.find_font_family(family)) =>
            {
                Err(format!("no font named \"{family}\" is installed"))
            }
            Value::Text(_) | Value::Bool(_) | Value::Int(_) | Value::Float(_) => Ok(change),
        });
        match typed {
            Ok(change) => {
                // Typed back as it was: nothing to do or to write. (A
                // color is not in the config; setting it checks for
                // itself.)
                let mut after = self.prefs.config.clone();
                if !change.apply(&mut after) {
                    return;
                }
                if after != self.prefs.config || matches!(change.setting, Setting::Color(_)) {
                    self.apply_setting(&change);
                }
            }
            Err(why) => self.flash_notice(format!("not changed — {why}"), NoticeTone::Warning),
        }
    }
}
