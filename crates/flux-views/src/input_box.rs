use flux_cells::Cell;
use flux_history::History;
use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press};

use crate::constants::{CTRL_C, CTRL_D, CTRL_L, LINE_BREAKS};
use crate::line_edit::{Answer, LineEdit, control_letter};

mod draw;
mod laid;
mod walk;

pub use draw::input_box_height;
pub(crate) use draw::{BoxView, points_tall};
use walk::Walk;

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
    // While its line is one of the commands run before.
    walk: Option<Walk>,
    cells_of: CellsOf,
}

// What a key did at the box, for whoever has the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKey {
    // The line, or where its caret is, is another.
    Edited,
    Nothing,
    // Up, which starts a walk back through the history: whoever has that is
    // to see whether there is more of it. The line is another but where there
    // was nothing to go back to.
    WalkBegins { is_edited: bool },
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
            walk: None,
            cells_of,
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        self.line.text()
    }

    // The history is every pane's, and lent with the key.
    pub fn key(&mut self, key: &KeyInput, held: Modifiers, history: &History) -> BoxKey {
        let is_for_a_walk = self.line.composing().is_none()
            && key.press == Press::Pressed
            && held == Modifiers::default();
        match key.logical {
            Key::Named(NamedKey::ArrowUp) if is_for_a_walk => walk::back(self, history),
            Key::Named(NamedKey::ArrowDown) if is_for_a_walk => walk::forward(self, history),
            Key::Named(NamedKey::Escape) if is_for_a_walk => walk::leave(self),
            _ => self.key_in_the_line(key, held),
        }
    }

    // Enter alone submits: with a modifier it is kept for a line break, once
    // the box holds more than one line. The line is a person's own once they
    // edit it, wherever it came from.
    fn key_in_the_line(&mut self, key: &KeyInput, held: Modifiers) -> BoxKey {
        let is_the_lines_alone = self.line.composing().is_some() || key.press != Press::Pressed;
        let did = match control_letter(key, held).filter(|_| !is_the_lines_alone) {
            Some('c') => {
                self.clear();
                return BoxKey::ToTheShell(CTRL_C);
            }
            Some('d') if self.text().is_empty() => return BoxKey::ToTheShell(CTRL_D),
            Some('d') if self.line.delete_forward() => Answer::Edited,
            Some('d') => Answer::Nothing,
            Some('l') => return BoxKey::ToTheShell(CTRL_L),
            _ => self.line.key(key, held),
        };
        match did {
            Answer::Edited => {
                self.walk = None;
                BoxKey::Edited
            }
            Answer::Moved => BoxKey::Edited,
            Answer::Enter if held == Modifiers::default() => {
                self.walk = None;
                BoxKey::Submit
            }
            Answer::Enter | Answer::Escape | Answer::Nothing => BoxKey::Nothing,
        }
    }

    pub fn compose(&mut self, composing: &Composing) -> bool {
        self.line.compose(composing)
    }

    pub fn composed(&mut self, text: &str) -> bool {
        let ended = self.line.stop_composing();
        let is_edited = self.line.insert(text);
        if is_edited {
            self.walk = None;
        }
        is_edited || ended
    }

    // The keys are no longer its: text half made is dropped.
    pub fn stop_composing(&mut self) -> bool {
        self.line.stop_composing()
    }

    // At the caret. It holds one line, so a line's end is a space there, and
    // so is a tab.
    pub fn paste(&mut self, text: &str) -> bool {
        self.composed(&on_one_line(text))
    }

    // What was typed before there was a box to type in: before what is being
    // typed, which a walk through the history has put away. True when what is
    // shown changed.
    pub fn put_in_front(&mut self, text: &str) -> bool {
        let text = on_one_line(text);
        match &mut self.walk {
            Some(walk) => {
                walk.put_in_front(&text);
                false
            }
            None => self.line.put_in_front(&text),
        }
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.walk = None;
    }
}

fn on_one_line(text: &str) -> String {
    let breaks = |character: char| {
        matches!(character, '\n' | '\r' | '\t') || LINE_BREAKS.contains(&character)
    };
    text.replace("\r\n", "\n").replace(breaks, " ")
}
