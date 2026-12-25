use std::fmt::{self, Debug, Formatter};
use std::mem;

use flux_history::History;

use super::{BoxKey, InputBox};
use crate::line_edit::{Holds, LineEdit};

// A walk through the commands run before, or a search of them: the place of the
// one in the box, or none where nothing was found, and what was being typed,
// with its caret, to come back to.
#[derive(Clone)]
pub(super) struct Walk {
    pub(super) place: Option<usize>,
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

// A command the box cannot hold as it is, with a control character in it, is
// passed over: without that it would be another command.
pub(super) fn is_held(command: &str) -> bool {
    Holds::Lines.takes(command)
}

pub(super) fn back(input_box: &mut InputBox, history: &History) -> BoxKey {
    let is_first = input_box.walk.is_none();
    let from = input_box.stood_on().unwrap_or_else(|| history.end());
    let is_edited = history
        .before(from, is_held)
        .is_some_and(|(place, command)| stand_on(input_box, Some(place), command));
    if is_first {
        BoxKey::WalkBegins { is_edited }
    } else if is_edited {
        BoxKey::Edited
    } else {
        BoxKey::Nothing
    }
}

// Past the newest is what was being typed.
pub(super) fn forward(input_box: &mut InputBox, history: &History) -> BoxKey {
    let newer = input_box
        .stood_on()
        .and_then(|place| history.after(place, is_held));
    match newer {
        Some((place, command)) if stand_on(input_box, Some(place), command) => BoxKey::Edited,
        _ if leave(input_box) => BoxKey::Edited,
        _ => BoxKey::Nothing,
    }
}

// Back to what was being typed. False where there is no walk to leave.
pub(super) fn leave(input_box: &mut InputBox) -> bool {
    let walk = input_box.walk.take();
    walk.is_some_and(|walk| {
        input_box.line = walk.draft;
        true
    })
}

// The command stood on takes the place of what was being typed, as one edit,
// so that an undo has that again. With none stood on it is as `leave`.
pub(super) fn keep(input_box: &mut InputBox) -> bool {
    let command = input_box.text().to_owned();
    let is_stood_on = input_box.stood_on().is_some();
    let was_walking = leave(input_box);
    if was_walking && is_stood_on {
        let _edited = input_box.line.replace(0..input_box.text().len(), &command);
        // There may be no room for it beside a draft the shell added to.
        if input_box.text() != command
            && let Some(line) = LineEdit::holding(Holds::Lines, &command)
        {
            input_box.line = line;
        }
    }
    was_walking
}

pub(super) fn stand_on(input_box: &mut InputBox, place: Option<usize>, text: &str) -> bool {
    let Some(line) = LineEdit::holding(Holds::Lines, text) else {
        return false;
    };
    let was = mem::replace(&mut input_box.line, line);
    match &mut input_box.walk {
        Some(walk) => walk.place = place,
        None => input_box.walk = Some(Walk { place, draft: was }),
    }
    true
}
