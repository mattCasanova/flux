use flux_cells::Cell;
use flux_input::{Composing, KeyInput, Modifiers, Press};

use crate::constants::{CTRL_C, CTRL_D, CTRL_L, LINE_BREAKS};
use crate::line_edit::{Answer, LineEdit, control_letter};

mod draw;
mod laid;

pub use draw::input_box_height;
pub(crate) use draw::{BoxView, points_tall};

// Which cells a line of text takes in a terminal. The terminal's own to say,
// so a line stands in the box as it will in the column once it has run.
pub type CellsOf = fn(&str) -> Vec<Cell>;

// The box a line for the shell is typed in, at a pane's foot, and one
// object: it holds the text and the caret, takes the keys and draws itself
// (`draw.rs`). Whether they are its to take is whose it is to say, as that
// turns on the shell.
#[derive(Clone, Debug)]
pub struct InputBox {
    line: LineEdit,
    cells_of: CellsOf,
}

// What a key did at the box, for whoever has the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKey {
    Edited,
    Nothing,
    // The line is to be run.
    Submit,
    // The key is the shell's: an interrupt, which empties the box too, an end
    // of input where the box is empty, or a clear of the screen. By the one
    // byte a terminal sends for it.
    ToTheShell(u8),
}

impl InputBox {
    #[must_use]
    pub const fn new(cells_of: CellsOf) -> Self {
        Self {
            line: LineEdit::new(),
            cells_of,
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.line.text()
    }

    // Enter alone submits: with a modifier it is kept for a line break, once
    // the box holds more than one line.
    pub fn key(&mut self, key: &KeyInput, held: Modifiers) -> BoxKey {
        if self.line.composing().is_none() && key.press == Press::Pressed {
            match control_letter(key, held) {
                Some('c') => {
                    self.line.clear();
                    return BoxKey::ToTheShell(CTRL_C);
                }
                Some('d') if self.text().is_empty() => return BoxKey::ToTheShell(CTRL_D),
                Some('d') => {
                    let before = self.text().len();
                    self.line.delete_forward();
                    return if self.text().len() == before {
                        BoxKey::Nothing
                    } else {
                        BoxKey::Edited
                    };
                }
                Some('l') => return BoxKey::ToTheShell(CTRL_L),
                _ => {}
            }
        }
        match self.line.key(key, held) {
            Answer::Edited => BoxKey::Edited,
            Answer::Enter if held == Modifiers::default() => BoxKey::Submit,
            Answer::Enter | Answer::Escape | Answer::Nothing => BoxKey::Nothing,
        }
    }

    pub fn compose(&mut self, composing: &Composing) -> bool {
        self.line.compose(composing)
    }

    pub fn composed(&mut self, text: &str) -> bool {
        self.line.composed(text)
    }

    // The keys are no longer its: text half made is dropped.
    pub fn stop_composing(&mut self) -> bool {
        self.line.stop_composing()
    }

    // At the caret. It holds one line, so a line's end is a space there, and
    // so is a tab.
    pub fn paste(&mut self, text: &str) -> bool {
        self.line.composed(&on_one_line(text))
    }

    // What was typed before there was a box to type in.
    pub fn put_in_front(&mut self, text: &str) -> bool {
        self.line.put_in_front(&on_one_line(text))
    }

    pub fn clear(&mut self) {
        self.line.clear();
    }
}

fn on_one_line(text: &str) -> String {
    let breaks = |character: char| {
        matches!(character, '\n' | '\r' | '\t') || LINE_BREAKS.contains(&character)
    };
    text.replace("\r\n", "\n").replace(breaks, " ")
}
