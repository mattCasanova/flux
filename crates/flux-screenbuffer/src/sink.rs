use alacritty_terminal::Term;
use alacritty_terminal::vte::ansi::{self, Handler as _};
use flux_core_parser::{
    Charset, CharsetSlot, CursorShape, CursorStyle, KeyboardApply, KeyboardModes, LineErase, Link,
    Look, Mode, ModifyOtherKeys, PrivateMode, Rgb, ScreenErase, Sink, TabClear, TextPath,
    TextUpdate,
};

use crate::listener::{Answers, Listener};
use crate::sink_kinds::{keyboard, look, mode, private_mode, rgb, shape, slot};

// The core's parser tells the library's screen. Each call the parser
// makes is the one the library's own parser made for the same bytes:
// the core's tests hold the two to each other. A run of text comes a
// character at a time, as the library takes it. The pointer's shape
// (OSC 22) is not handed on: the library does nothing with it. Nor
// is the question of the screen's size in pixels, which the library
// would hand back to be answered: the screen answers it, down the
// queue the library's own answers go down.
pub(crate) struct ToLibrary<'a>(pub(crate) &'a mut Term<Listener>, pub(crate) &'a Answers);

impl Sink for ToLibrary<'_> {
    fn character(&mut self, character: char) {
        self.0.input(character);
    }

    fn bell(&mut self) {
        self.0.bell();
    }
    fn backspace(&mut self) {
        self.0.backspace();
    }
    fn tab(&mut self, count: u16) {
        self.0.put_tab(count);
    }
    fn line_feed(&mut self) {
        self.0.linefeed();
    }
    fn carriage_return(&mut self) {
        self.0.carriage_return();
    }
    fn substitute(&mut self) {
        self.0.substitute();
    }
    fn shift_charset(&mut self, to: CharsetSlot) {
        self.0.set_active_charset(slot(to));
    }
    fn set_charset(&mut self, at: CharsetSlot, charset: Charset) {
        let old = match charset {
            Charset::Ascii => ansi::StandardCharset::Ascii,
            Charset::LineDrawing => ansi::StandardCharset::SpecialCharacterAndLineDrawing,
        };
        self.0.configure_charset(slot(at), old);
    }

    fn reverse_index(&mut self) {
        self.0.reverse_index();
    }
    fn set_tab_stop(&mut self) {
        self.0.set_horizontal_tabstop();
    }
    fn save_cursor(&mut self) {
        self.0.save_cursor_position();
    }
    fn restore_cursor(&mut self) {
        self.0.restore_cursor_position();
    }
    fn alignment_test(&mut self) {
        self.0.decaln();
    }
    fn set_keypad_application(&mut self) {
        self.0.set_keypad_application_mode();
    }
    fn unset_keypad_application(&mut self) {
        self.0.unset_keypad_application_mode();
    }
    fn reset(&mut self) {
        self.0.reset_state();
    }

    fn go_to(&mut self, row: u16, column: u16) {
        self.0.goto(i32::from(row), usize::from(column));
    }
    fn go_to_row(&mut self, row: u16) {
        self.0.goto_line(i32::from(row));
    }
    fn go_to_column(&mut self, column: u16) {
        self.0.goto_col(usize::from(column));
    }
    fn up(&mut self, rows: u16) {
        self.0.move_up(usize::from(rows));
    }
    fn down(&mut self, rows: u16) {
        self.0.move_down(usize::from(rows));
    }
    fn forward(&mut self, columns: u16) {
        self.0.move_forward(usize::from(columns));
    }
    fn backward(&mut self, columns: u16) {
        self.0.move_backward(usize::from(columns));
    }
    fn down_and_return(&mut self, rows: u16) {
        self.0.move_down_and_cr(usize::from(rows));
    }
    fn up_and_return(&mut self, rows: u16) {
        self.0.move_up_and_cr(usize::from(rows));
    }
    fn forward_tabs(&mut self, count: u16) {
        self.0.move_forward_tabs(count);
    }
    fn backward_tabs(&mut self, count: u16) {
        self.0.move_backward_tabs(count);
    }

    fn insert_blanks(&mut self, count: u16) {
        self.0.insert_blank(usize::from(count));
    }
    fn erase_characters(&mut self, count: u16) {
        self.0.erase_chars(usize::from(count));
    }
    fn delete_characters(&mut self, count: u16) {
        self.0.delete_chars(usize::from(count));
    }
    fn insert_lines(&mut self, count: u16) {
        self.0.insert_blank_lines(usize::from(count));
    }
    fn delete_lines(&mut self, count: u16) {
        self.0.delete_lines(usize::from(count));
    }
    fn scroll_up(&mut self, rows: u16) {
        self.0.scroll_up(usize::from(rows));
    }
    fn scroll_down(&mut self, rows: u16) {
        self.0.scroll_down(usize::from(rows));
    }
    fn erase_line(&mut self, erase: LineErase) {
        self.0.clear_line(match erase {
            LineErase::Right => ansi::LineClearMode::Right,
            LineErase::Left => ansi::LineClearMode::Left,
            LineErase::All => ansi::LineClearMode::All,
        });
    }
    fn erase_screen(&mut self, erase: ScreenErase) {
        self.0.clear_screen(match erase {
            ScreenErase::Below => ansi::ClearMode::Below,
            ScreenErase::Above => ansi::ClearMode::Above,
            ScreenErase::All => ansi::ClearMode::All,
            ScreenErase::Saved => ansi::ClearMode::Saved,
        });
    }
    fn clear_tabs(&mut self, clear: TabClear) {
        self.0.clear_tabs(match clear {
            TabClear::Current => ansi::TabulationClearMode::Current,
            TabClear::All => ansi::TabulationClearMode::All,
        });
    }
    fn set_tabs(&mut self, interval: u16) {
        self.0.set_tabs(interval);
    }
    fn set_scroll_region(&mut self, top: u16, bottom: Option<u16>) {
        self.0
            .set_scrolling_region(usize::from(top), bottom.map(usize::from));
    }

    fn look(&mut self, of: Look) {
        self.0.terminal_attribute(look(of));
    }
    fn set_mode(&mut self, of: Mode) {
        self.0.set_mode(mode(of));
    }
    fn unset_mode(&mut self, of: Mode) {
        self.0.unset_mode(mode(of));
    }
    fn set_private_mode(&mut self, of: PrivateMode) {
        self.0.set_private_mode(private_mode(of));
    }
    fn unset_private_mode(&mut self, of: PrivateMode) {
        self.0.unset_private_mode(private_mode(of));
    }

    fn identify(&mut self, intermediate: Option<char>) {
        self.0.identify_terminal(intermediate);
    }
    fn device_status(&mut self, asked: u16) {
        self.0.device_status(usize::from(asked));
    }
    fn report_mode(&mut self, of: Mode) {
        self.0.report_mode(mode(of));
    }
    fn report_private_mode(&mut self, of: PrivateMode) {
        self.0.report_private_mode(private_mode(of));
    }
    fn report_size_in_pixels(&mut self) {
        self.1.give_pixels();
    }
    fn report_size_in_cells(&mut self) {
        self.0.text_area_size_chars();
    }
    fn report_keyboard_modes(&mut self) {
        self.0.report_keyboard_mode();
    }
    fn report_modify_other_keys(&mut self) {
        self.0.report_modify_other_keys();
    }

    fn set_cursor_style(&mut self, style: Option<CursorStyle>) {
        self.0
            .set_cursor_style(style.map(|style| ansi::CursorStyle {
                shape: shape(style.shape),
                blinking: style.blinking,
            }));
    }
    fn set_cursor_shape(&mut self, of: CursorShape) {
        self.0.set_cursor_shape(shape(of));
    }
    fn push_keyboard_modes(&mut self, modes: KeyboardModes) {
        self.0.push_keyboard_mode(keyboard(modes));
    }
    fn pop_keyboard_modes(&mut self, count: u16) {
        self.0.pop_keyboard_modes(count);
    }
    fn set_keyboard_modes(&mut self, modes: KeyboardModes, apply: KeyboardApply) {
        let old = match apply {
            KeyboardApply::Replace => ansi::KeyboardModesApplyBehavior::Replace,
            KeyboardApply::Union => ansi::KeyboardModesApplyBehavior::Union,
            KeyboardApply::Difference => ansi::KeyboardModesApplyBehavior::Difference,
        };
        self.0.set_keyboard_mode(keyboard(modes), old);
    }
    fn set_modify_other_keys(&mut self, of: ModifyOtherKeys) {
        self.0.set_modify_other_keys(match of {
            ModifyOtherKeys::Reset => ansi::ModifyOtherKeys::Reset,
            ModifyOtherKeys::EnableExceptWellDefined => {
                ansi::ModifyOtherKeys::EnableExceptWellDefined
            }
            ModifyOtherKeys::EnableAll => ansi::ModifyOtherKeys::EnableAll,
        });
    }
    fn set_text_path(&mut self, path: TextPath, update: TextUpdate) {
        let old_path = match path {
            TextPath::Default => ansi::ScpCharPath::Default,
            TextPath::LeftToRight => ansi::ScpCharPath::LTR,
            TextPath::RightToLeft => ansi::ScpCharPath::RTL,
        };
        let old_update = match update {
            TextUpdate::ImplementationDependant => ansi::ScpUpdateMode::ImplementationDependant,
            TextUpdate::DataToPresentation => ansi::ScpUpdateMode::DataToPresentation,
            TextUpdate::PresentationToData => ansi::ScpUpdateMode::PresentationToData,
        };
        self.0.set_scp(old_path, old_update);
    }

    fn set_title(&mut self, title: Option<&str>) {
        self.0.set_title(title.map(str::to_owned));
    }
    fn push_title(&mut self) {
        self.0.push_title();
    }
    fn pop_title(&mut self) {
        self.0.pop_title();
    }
    fn set_color(&mut self, index: u16, of: Rgb) {
        self.0.set_color(usize::from(index), rgb(of));
    }
    fn ask_color(&mut self, prefix: &str, index: u16, ends_with: &str) {
        self.0
            .dynamic_color_sequence(prefix.to_owned(), usize::from(index), ends_with);
    }
    fn reset_color(&mut self, index: u16) {
        self.0.reset_color(usize::from(index));
    }
    fn set_link(&mut self, link: Option<Link<'_>>) {
        self.0.set_hyperlink(link.map(|link| ansi::Hyperlink {
            id: link.id.map(str::to_owned),
            uri: link.uri.to_owned(),
        }));
    }
    fn clipboard_store(&mut self, clipboard: u8, base64: &[u8]) {
        self.0.clipboard_store(clipboard, base64);
    }
    fn clipboard_load(&mut self, clipboard: u8, ends_with: &str) {
        self.0.clipboard_load(clipboard, ends_with);
    }
}
