use std::fmt::{self, Debug, Formatter};
use std::mem;

use flux_history::History;

use super::{BoxKey, InputBox};
use crate::line_edit::{LineEdit, holds};

// A walk through the commands run before: the place of the one in the box,
// and what was being typed, with its caret, to come back to.
#[derive(Clone)]
pub(super) struct Walk {
    place: usize,
    draft: LineEdit,
}

// A place says how much a person's history holds.
impl Debug for Walk {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Walk {
    pub(super) fn put_in_front(&mut self, text: &str) {
        let _changed = self.draft.put_in_front(text);
    }
}

// A command the box cannot hold as it is, one of several lines or with a tab
// in it, is passed over: put on one line it would be another command. The step
// that gives the box several lines takes that out, and has Up walk from its
// first line and Down from its last.
pub(super) fn back(input_box: &mut InputBox, history: &History) -> BoxKey {
    let from = input_box.walk.as_ref().map(|walk| walk.place);
    let older = history.before(from.unwrap_or_else(|| history.end()), holds);
    let is_edited = older.is_some_and(|older| stand_on(input_box, older));
    match from {
        None => BoxKey::WalkBegins { is_edited },
        Some(_) if is_edited => BoxKey::Edited,
        Some(_) => BoxKey::Nothing,
    }
}

// Past the newest is what was being typed.
pub(super) fn forward(input_box: &mut InputBox, history: &History) -> BoxKey {
    let Some(walk) = &input_box.walk else {
        return BoxKey::Nothing;
    };
    match history.after(walk.place, holds) {
        Some(newer) if stand_on(input_box, newer) => BoxKey::Edited,
        _ => leave(input_box),
    }
}

pub(super) fn leave(input_box: &mut InputBox) -> BoxKey {
    let Some(walk) = input_box.walk.take() else {
        return BoxKey::Nothing;
    };
    input_box.line = walk.draft;
    BoxKey::Edited
}

fn stand_on(input_box: &mut InputBox, (place, command): (usize, &str)) -> bool {
    let Some(line) = LineEdit::holding(command) else {
        return false;
    };
    let was = mem::replace(&mut input_box.line, line);
    match &mut input_box.walk {
        Some(walk) => walk.place = place,
        None => input_box.walk = Some(Walk { place, draft: was }),
    }
    true
}
