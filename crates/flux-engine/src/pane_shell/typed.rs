use std::mem;

use flux_complete::{Unoffered, asked};
use flux_input::{Key, Modifiers, NamedKey, Press};
use flux_keys::{key_bytes, paste_bytes, paths_as_typed};
use flux_paneframe::{PaneFrame, Picking, Selecting};
use flux_views::{BoxKey, BoxPaste};

use super::{PaneShell, picks};
use crate::asks::read;
use crate::completion::CompletionFound;
use crate::pane_box::completes::{self, Completed};
use crate::picking::{NoPick, Offered, Pick};
use crate::recalling::Lent;
use crate::shell::Sent;
use crate::typing::{NewInPane, Outcome, Pasted, ReadBy, Typed, Typing, in_the_box, with_the_box};

// What is typed goes to the pane's box while that has the keys, and else
// is sent the shell's program. What is given back is what the pane then
// shows, where that is new: what is sent puts the view at rest. What the
// shell echoes comes back as news of it, and is no part of this.
pub(super) fn type_in(pane: &mut PaneShell, typing: Typing<'_>) -> Typed<NewInPane> {
    match typing {
        Typing::Paste(pasted) => paste(pane, pasted),
        typing => {
            let written = takes_until_the_first_prompt(pane);
            typed_now(pane, typing).map(|new| NewInPane {
                frame: new.frame.or(written),
                ..new
            })
        }
    }
}

// Before the first prompt a key asks the shell now: the line editor may
// have taken the terminal, or a question may have, with news of that
// still on its way. After that a key goes by the last take, as it
// always did. A pane with no box has no first prompt to wait for.
fn takes_until_the_first_prompt(pane: &mut PaneShell) -> Option<PaneFrame> {
    let waiting = !pane.pane_box.may_submit()
        && (pane.pane_box.has_keys() || pane.pane_box.awaits_a_prompt());
    if waiting { pane.take() } else { None }
}

fn typed_now(pane: &mut PaneShell, typing: Typing<'_>) -> Typed<NewInPane> {
    match typing {
        Typing::Paste(pasted) => paste(pane, pasted),
        _ if box_has_the_keys(pane) => {
            if let Some(stepped) = picks::arrow(pane, typing) {
                return stepped;
            }
            let marks = pane.selects || pane.picked.is_some();
            let before = marks.then(|| pane.pane_box.text().to_owned());
            let escapes = is_an_escape(typing);
            let typed = type_in_the_box(pane, typing);
            let typed = with_the_box_fitted(pane, typed);
            let is_left = escapes && !typed.new.in_the_box;
            let is_another = before.is_some_and(|before| before != pane.pane_box.text());
            if is_left || is_another {
                deselected(pane, typed)
            } else {
                typed
            }
        }
        // What a key sends is the encoder's to say, by what the
        // program asked: nothing above this knows what Enter
        // sends.
        Typing::Key {
            key,
            held,
            keyboard,
            ..
        } => match key_bytes(key, held, keyboard, read(pane.modes).keys) {
            Some(bytes) => typed(pane, bytes),
            None => Typed::nothing(),
        },
        Typing::Composed(composed) => typed(pane, composed.text.as_bytes().to_vec()),
        // Text still being put together is not shown at a program's
        // cursor yet, and none of it is its shell's: the method sends
        // what it made as text composed, and the keys it took
        // are not sent as keys at all.
        Typing::Composing(_) => Typed::nothing(),
    }
}

// What was selected of the output, and the block picked out of it, are let go
// by an edit of the line, or by an Escape the box has no use for: the old
// Flux's rules.
fn deselected(pane: &mut PaneShell, typed: Typed<NewInPane>) -> Typed<NewInPane> {
    let unpicked = picks::pick(pane, Picking::Nothing);
    let without = pane.select(Selecting::Ends).or(unpicked);
    typed.map(|new| NewInPane {
        frame: without.or(new.frame),
        ..new
    })
}

fn is_an_escape(typing: Typing<'_>) -> bool {
    match typing {
        Typing::Key { key, held, .. } => {
            key.press == Press::Pressed
                && key.logical == Key::Named(NamedKey::Escape)
                && held == Modifiers::default()
        }
        Typing::Composed(_) | Typing::Composing(_) | Typing::Paste(_) => false,
    }
}

// An Enter hands the shell the line, and the keys are the program's from
// then on. What the box has no use for is no key of the program's: it
// reads none now.
fn type_in_the_box(pane: &mut PaneShell, typing: Typing<'_>) -> Typed<NewInPane> {
    let edited = match typing {
        Typing::Key {
            key,
            held,
            history,
            date,
            by,
            ..
        } => match pane
            .pane_box
            .key(key, held, Lent { history, date }, pane.size.grid.columns)
        {
            BoxKey::Edited => {
                pane.waits_to_tab = false;
                true
            }
            BoxKey::Nothing => false,
            BoxKey::WalkBegins { is_edited } => {
                pane.waits_to_tab = false;
                pane.for_history.walk_began = true;
                is_edited
            }
            BoxKey::Submit => {
                pane.waits_to_tab = false;
                return submit(pane);
            }
            BoxKey::Completes => tab_or_wait(pane, by),
            BoxKey::ToTheShell(byte) => {
                pane.waits_to_tab = false;
                return with_the_box(typed_by(pane, |pane| pane.send(vec![byte])));
            }
        },
        Typing::Composing(composing) => {
            pane.waits_to_tab = false;
            pane.pane_box.compose(composing)
        }
        Typing::Composed(composed) => {
            pane.waits_to_tab = false;
            pane.pane_box.composed(&composed.text)
        }
        Typing::Paste(pasted) => return paste(pane, pasted),
    };
    in_the_box(edited)
}

// An answer came to a Tab. It is no typing: a view that was scrolled stays.
pub(super) fn completed(pane: &mut PaneShell, edited: bool) -> NewInPane {
    with_the_box_fitted(pane, in_the_box(edited)).new
}

// A relative name is of the pane's folder. Until the first prompt is
// open that folder may not have been said yet: the Tab waits for it.
// The prompt's start can be taken with the folder still unread, so the
// wait is until the prompt is open, not until it is drawn.
fn tab_or_wait(pane: &mut PaneShell, by: ReadBy<'_>) -> bool {
    let around = pane.around(by);
    if !pane.pane_box.may_submit()
        && pane.pane_box.has_keys()
        && pane.told.folder().is_none()
        && matches!(
            asked(pane.pane_box.text(), pane.pane_box.caret(), &around),
            Err(Unoffered::PanesFolderUnknown)
        )
    {
        pane.waits_to_tab = true;
        return false;
    }
    pane.waits_to_tab = false;
    completes::tab(&mut pane.pane_box, &around)
}

pub(super) fn tab_that_waited(pane: &mut PaneShell, by: ReadBy<'_>) -> NewInPane {
    if !pane.waits_to_tab {
        return NewInPane::default();
    }
    if pane.told.folder().is_none() {
        if pane.pane_box.may_submit() || !pane.pane_box.has_keys() {
            pane.waits_to_tab = false;
        }
        return NewInPane::default();
    }
    pane.waits_to_tab = false;
    if !pane.pane_box.has_keys() {
        return NewInPane::default();
    }
    let around = pane.around(by);
    let edited = completes::tab(&mut pane.pane_box, &around);
    completed(pane, edited)
}

// A press on a button of the strip at the window's foot, the old Flux's
// rules: nothing is offered while a program has the keys, nor over a line
// that has words of its own, which are not the strip's to replace.
pub(super) fn offer(pane: &mut PaneShell, pick: Pick, by: ReadBy<'_>) -> Offered<NewInPane> {
    let refuse = |why| Offered {
        new: NewInPane::default(),
        refused: Some(why),
    };
    let written = takes_until_the_first_prompt(pane);
    let offered = if !box_has_the_keys(pane) {
        refuse(NoPick::ProgramRuns(pick))
    } else if !Pick::may_type_over(pane.pane_box.text()) {
        refuse(NoPick::LineHasWords(pick))
    } else {
        pane.waits_to_tab = false;
        let around = pane.around(by);
        let came = completes::summon(&mut pane.pane_box, pick, &around);
        offered(pane, came)
    };
    offered.map(|new| NewInPane {
        frame: new.frame.or(written),
        ..new
    })
}

// The shell is asked first what it has, with a take, as a paste asks it: a
// `cd` typed ahead, with news of it still on its way, has it in another
// folder than the one that was looked at.
pub(super) fn answered(
    pane: &mut PaneShell,
    found: &CompletionFound,
    by: ReadBy<'_>,
) -> Offered<NewInPane> {
    let written = pane.take();
    let around = pane.around(by);
    let came = completes::answered(&mut pane.pane_box, found, &around);
    offered(pane, came).map(|new| NewInPane {
        frame: new.frame.or(written),
        ..new
    })
}

fn offered(pane: &mut PaneShell, came: Completed) -> Offered<NewInPane> {
    let refused = match came {
        Completed::Unoffered(pick) => Some(NoPick::NothingThere(pick)),
        Completed::Nothing | Completed::Shown | Completed::Runs => None,
    };
    Offered {
        new: completed(pane, came.is_shown()),
        refused,
    }
}

// A press on a row of the menu that is open over the box. A folder picked in
// the menu the strip opened is gone to at once.
pub(super) fn picked(pane: &mut PaneShell, index: usize) -> NewInPane {
    match completes::pick(&mut pane.pane_box, index) {
        Completed::Runs => submit(pane).new,
        other @ (Completed::Nothing | Completed::Shown | Completed::Unoffered(_)) => {
            completed(pane, other.is_shown())
        }
    }
}

// The frame has room for the rows the box has now, and comes with them: a
// pane is drawn from neither without the other.
fn with_the_box_fitted(pane: &mut PaneShell, typed: Typed<NewInPane>) -> Typed<NewInPane> {
    if !pane.fits_the_box() {
        return typed;
    }
    let fitted = pane.take();
    typed.map(|new| NewInPane {
        frame: fitted.or(new.frame),
        ..new
    })
}

fn submit(pane: &mut PaneShell) -> Typed<NewInPane> {
    if !pane.pane_box.may_submit() {
        pane.pane_box.wait_to_submit();
        return with_the_box(in_the_box(false));
    }
    let line = pane.pane_box.submit();
    // Its caret goes.
    let typed = with_the_box(typed_by(pane, |pane| pane.hand_over(line)));
    deselected(pane, typed)
}

const fn box_has_the_keys(pane: &PaneShell) -> bool {
    pane.pane_box.has_keys()
}

// What a paste sends is the encoder's to say, as a key's is:
// in its marks where the program asked for them. That is asked
// of the shell now, with a take, as a turn of the wheel asks
// it, and not read as the last take left it: a paste that lands
// just after vim asked for marks, with news of that still on
// its way, would else go in as keys typed, and one just after
// vim left would hand a shell that asked for none the marks. A
// key does not ask: it goes by the last take, as it always did.
//
// Files are written here, as paths typed to a program: a shell
// or a program whose own line cannot be seen, so each path is
// spelled for no quote open (`paths_as_typed`). The paths go in
// the marks too, and in the box as they are.
fn paste(pane: &mut PaneShell, pasted: Pasted<'_>) -> Typed<NewInPane> {
    let written = pane.take();
    let (text, left_out) = match pasted {
        Pasted::Text(text) => (text.to_owned(), 0),
        Pasted::Files(files) => {
            let paths = paths_as_typed(files);
            (paths.text, paths.left_out)
        }
    };
    let typed = if box_has_the_keys(pane) {
        pane.waits_to_tab = false;
        let typed = match pane.pane_box.paste(&text) {
            BoxPaste::Edited => deselected(pane, in_the_box(true)),
            BoxPaste::Nothing => in_the_box(false),
            BoxPaste::TooLong => Typed {
                outcome: Outcome::TooLong,
                ..Typed::nothing()
            },
        };
        with_the_box_fitted(pane, typed)
    } else {
        let marked = read(pane.modes).marked_paste;
        typed(pane, paste_bytes(&text, marked))
    };
    let outcome = match typed.outcome {
        nothing_went @ (Outcome::Refused | Outcome::TooLong) => nothing_went,
        _ if left_out > 0 => Outcome::NamesLeftOut,
        other => other,
    };
    Typed { outcome, ..typed }.map(|new| NewInPane {
        frame: new.frame.or(written),
        ..new
    })
}

// Whatever is sent a program as typed finds the view at rest,
// as in the old Flux: what is typed is echoed at the cursor,
// and a view scrolled up would show none of it. A key that
// sends nothing (Cmd held, a key let go) leaves the view where
// it is. Where no wheel has turned the view, the shell is asked
// nothing, and the key is sent as it always was: nothing here
// waits on the shell then. Nothing to send is nothing typed:
// text of no characters, from an input method or a paste.
//
// What became of the send comes back with the frame: a paste
// refused is said on screen by whoever pasted.
fn typed(pane: &mut PaneShell, bytes: Vec<u8>) -> Typed<NewInPane> {
    if bytes.is_empty() {
        return Typed::nothing();
    }
    typed_by(pane, |pane| pane.send_past_the_box(bytes))
}

fn typed_by(pane: &mut PaneShell, send: impl FnOnce(&mut PaneShell) -> Sent) -> Typed<NewInPane> {
    let rested = mem::take(&mut pane.wheel_turned);
    if rested {
        pane.shell.rest();
    }
    let outcome = match send(pane) {
        Sent::Taken => Outcome::Taken,
        Sent::Refused => Outcome::Refused,
    };
    Typed {
        new: NewInPane {
            frame: if rested { pane.take() } else { None },
            in_the_box: false,
        },
        outcome,
    }
}
