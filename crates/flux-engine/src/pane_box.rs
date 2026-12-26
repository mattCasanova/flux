use std::path::PathBuf;
use std::time::Instant;

use flux_complete::{Around, Edit, Look};
use flux_history::History;
use flux_input::{Composing, KeyInput, Modifiers, Wheel};
use flux_math::{PaneHeights, TerminalSize};
use flux_mux::PaneId;
use flux_paneframe::{By, Facts, HiddenBytes, Reply};
use flux_terminal::cells_of;
use flux_views::{BoxKey, BoxMenu, BoxPaste, BoxShown, InputBox, MenuKind, MenuStands, OpenMenu};

use crate::beside::Beside;
use crate::completing::{BoxAtTab, Came, Completing};
use crate::completion::CompletionFound;
use crate::constants::{ASK_AFTER, BOX_DIMS_AFTER};
use crate::handover::{Handover, Sending};
use crate::paths::PathsFound;
use crate::recalling::{Lent, Recalling};
use crate::typing::Undoing;

// A pane's box as its shell has it: what is typed in it (`InputBox`), what
// passed between the two (`Handover`), and who has the keys.
#[derive(Debug)]
pub(crate) struct PaneBox {
    pane: PaneId,
    input_box: InputBox,
    handover: Handover,
    // As the last take said.
    is_open: bool,
    keys: Keys,
    ask: Ask,
    completing: Completing,
    recalling: Recalling,
    beside: Beside,
    // As the last take said: a menu is of the folder it was opened in.
    folder: Option<HiddenBytes>,
}

// Whether the box has the keys, and since when it has not. Only the engine
// reads the clock, so that is stamped at the end of the change it was
// learned in, as a command's start is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keys {
    Here,
    JustGone,
    GoneSince(Instant),
    // For so long that it shows.
    Dim,
}

// When an ask is to go out, where one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    None,
    Wanted,
    DueAt(Instant),
}

// What the clock alone did.
#[derive(Debug)]
pub(crate) struct Ticked {
    pub(crate) ask: Option<Sending>,
    pub(crate) dims: bool,
}

impl PaneBox {
    pub(crate) fn new(pane: PaneId) -> Self {
        Self {
            pane,
            input_box: InputBox::new(cells_of),
            handover: Handover::default(),
            is_open: false,
            keys: Keys::JustGone,
            ask: Ask::None,
            completing: Completing::default(),
            recalling: Recalling::default(),
            beside: Beside::default(),
            folder: None,
        }
    }

    // Who a key, a paste and an input method are for, whose the caret is and
    // where it is: all ask this. It is the shell's program at once from an
    // Enter on, whatever was said of the box last.
    pub(crate) const fn has_keys(&self) -> bool {
        self.is_open && !self.handover.waits()
    }

    // As a take said.
    pub(crate) fn learn(&mut self, facts: &Facts, replies: Vec<Reply>) {
        for reply in replies {
            self.hears(&reply);
        }
        self.is_open = facts.box_is_open;
        if self.folder != facts.folder {
            self.folder.clone_from(&facts.folder);
            self.completing.stop();
        }
        // Of a line typed ahead at a prompt nobody saw, the command has only
        // now begun, and an ask due at the last prompt is not due at this.
        if self.handover.is_at(facts.prompts_opened) {
            self.keys = Keys::JustGone;
            self.ask = Ask::None;
            self.completing.stop();
        }
        self.note_who_has_the_keys();
        if !self.is_open || !self.handover.is_to_ask() {
            self.ask = Ask::None;
        } else if self.ask == Ask::None {
            self.ask = Ask::Wanted;
        } else {
            // It is due already.
        }
    }

    fn hears(&mut self, reply: &Reply) {
        let Some(came) = self.handover.replied(reply) else {
            log::debug!(
                "the shell of {:?} replies to what was not sent, and it is dropped",
                self.pane
            );
            return;
        };
        if came.is_taken {
            self.input_box.is_taken();
        }
        if self.input_box.put_in_front(&came.in_front) || came.is_taken {
            self.completing.stop();
        }
    }

    fn note_who_has_the_keys(&mut self) {
        if self.has_keys() {
            self.keys = Keys::Here;
            return;
        }
        self.stop_composing();
        self.completing.stop();
        if self.keys == Keys::Here {
            self.keys = Keys::JustGone;
        }
    }

    // The menu that is open has the key first, and here alone: what is no key of
    // a menu's is the box's as ever.
    pub(crate) fn key(
        &mut self,
        key: &KeyInput,
        held: Modifiers,
        lent: Lent<'_>,
        columns: u16,
    ) -> BoxKey {
        let came = self.completing.key(key, held);
        if came != Came::Nothing {
            let _is_shown = self.comes(came);
            return BoxKey::Edited;
        }
        let recalled = self.recalling.key(key, held, &mut self.input_box, lent);
        if let Some(did) = recalled {
            self.completing.stop();
            return did;
        }
        if self.takes_what_is_offered(key, held) {
            self.is_typed();
            return BoxKey::Edited;
        }
        let did = self.input_box.key(key, held, lent.history, columns);
        self.recalling.follow(&self.input_box, lent);
        match did {
            BoxKey::Nothing => {}
            // The one list gives way to the other.
            BoxKey::Completes => {
                let _was_walking = self.input_box.keep_what_is_stood_on();
            }
            BoxKey::Edited => self.is_typed(),
            BoxKey::WalkBegins { .. } | BoxKey::Submit | BoxKey::ToTheShell(_) => {
                self.completing.stop();
            }
        }
        did
    }

    fn takes_what_is_offered(&mut self, key: &KeyInput, held: Modifiers) -> bool {
        let taken = self.beside.taken_by(key, held);
        // Whatever was done since it was offered, it is of this very text.
        taken.is_some_and(|taken| {
            self.input_box.may_be_offered() && self.input_box.take_offered(taken)
        })
    }

    pub(crate) fn names_are(&mut self, said: &[u8]) {
        self.beside.names_are(said);
    }

    // While it has the keys: else what it shows is as it was. True when that
    // is another.
    pub(crate) fn looks_beside(&mut self, by: &Around, history: &History, colored: bool) -> bool {
        let history = self.completing.menu().is_none().then_some(history);
        self.has_keys() && self.beside.look(&self.input_box, by, history, colored)
    }

    pub(crate) fn paths_to_ask(&mut self) -> Vec<PathBuf> {
        self.beside.takes_what_to_ask()
    }

    pub(crate) fn paths_are(&mut self, found: PathsFound) {
        self.beside.hears(found);
    }

    pub(crate) fn text(&self) -> &str {
        self.input_box.text()
    }

    pub(crate) fn selected_text(&self) -> Option<&str> {
        self.input_box.selected_text()
    }

    pub(crate) fn began(&self) -> usize {
        self.input_box.began()
    }

    // Each closes the menu, as a caret put elsewhere does.
    pub(crate) fn select(&mut self, from: usize, to: usize, by: By) -> bool {
        self.completing.stop();
        self.input_box.select(from, to, by)
    }

    pub(crate) fn deselect(&mut self) -> bool {
        self.input_box.deselect()
    }

    pub(crate) fn cut(&mut self) -> bool {
        self.completing.stop();
        self.input_box.cut().is_some()
    }

    pub(crate) fn undo(&mut self, undoing: Undoing) -> bool {
        self.completing.stop();
        match undoing {
            Undoing::Undo => self.input_box.undo(),
            Undoing::Redo => self.input_box.redo(),
        }
    }

    // A Tab. True where the word is completed by now: else it may be once
    // what is to ask is answered.
    pub(crate) fn completes(&mut self, around: &Around) -> bool {
        let at = at_tab(&self.input_box, around);
        if let Some(edit) = self.completing.press(at) {
            return self.puts_in(edit);
        }
        let came = self.completing.hears_its_names(self.beside.names(), at);
        self.comes(came)
    }

    pub(crate) fn completion_to_ask(&mut self) -> Option<(u64, Look)> {
        self.completing.question()
    }

    pub(crate) fn completion_is(
        &mut self,
        CompletionFound { asked, found }: &CompletionFound,
        around: &Around,
    ) -> bool {
        let at = at_tab(&self.input_box, around);
        let came = self.completing.hears(asked.number, found.as_ref(), at);
        self.comes(came)
    }

    // True when what is shown changed.
    fn comes(&mut self, came: Came) -> bool {
        match came {
            Came::Nothing => false,
            Came::Menu => true,
            Came::Edit(edit) => self.puts_in(edit),
        }
    }

    fn puts_in(&mut self, edit: Edit) -> bool {
        self.input_box.replace(edit.over, &edit.text)
    }

    // By its number, as a press on it does. The menu closes.
    pub(crate) fn pick(&mut self, index: usize) -> bool {
        if self.completing.menu().is_none() {
            return self.recalling.pick(index, &mut self.input_box);
        }
        let came = self.completing.pick(index);
        let is_picked = came != Came::Nothing;
        let _is_another = self.comes(came);
        is_picked
    }

    // At a press on anything else. The command stood on stays in the box.
    pub(crate) fn close_the_menu(&mut self) -> bool {
        let was_open = self.menu().is_some();
        if self.completing.menu().is_some() {
            self.completing.stop();
        } else if was_open {
            let _was_walking = self.input_box.keep_what_is_stood_on();
        } else {
            // There is none.
        }
        was_open
    }

    // It has so many of its rows in view. With no room for one the names close,
    // as they would take keys unseen; a walk goes on without its list, as the
    // box shows how far it is.
    pub(crate) fn fit_the_menu(&mut self, in_view: Option<usize>) {
        let names = self.completing.menu_mut();
        match (in_view, names) {
            (Some(in_view), Some((menu, count))) => menu.fit(in_view, count),
            (None, Some(_)) => self.completing.stop(),
            (Some(in_view), None) => self.recalling.fit(in_view),
            (None, None) => self.recalling.hide(),
        }
    }

    // Before it is fitted: a list hidden for want of room is hidden again
    // where there is still none.
    pub(crate) const fn show_the_list(&mut self) {
        self.recalling.show();
    }

    // True when what is drawn changed.
    pub(crate) fn scroll_the_menu(&mut self, wheel: Wheel) -> bool {
        match self.completing.menu_mut() {
            Some((menu, count)) => menu.scroll(wheel, count),
            None => self.recalling.scroll(wheel, &mut self.input_box),
        }
    }

    pub(crate) fn menu(&self) -> Option<BoxMenu<'_>> {
        let Some((menu, rows, at)) = self.completing.menu() else {
            let recalled = self.recalling.menu(&self.input_box);
            return recalled.filter(|_| self.has_keys());
        };
        Some(BoxMenu {
            open: OpenMenu {
                menu,
                rows,
                kind: MenuKind::Names,
            },
            at: MenuStands::AtTheWord(at),
        })
    }

    fn is_typed(&mut self) {
        let caret = self.input_box.caret();
        self.completing.is_typed(self.input_box.text(), caret);
    }

    // A pane's size with the height its foot is to have for what the box
    // holds.
    pub(crate) fn fitted(&mut self, size: TerminalSize) -> TerminalSize {
        let heights = PaneHeights {
            box_grows: self.input_box.fit(size.grid, size.heights),
            ..size.heights
        };
        TerminalSize { heights, ..size }
    }

    // In a search nothing is shown of it until it is made.
    pub(crate) fn compose(&mut self, composing: &Composing) -> bool {
        if self.recalling.is_searching(&self.input_box) {
            return false;
        }
        let is_shown = self.input_box.compose(composing);
        if is_shown {
            self.completing.stop();
        }
        is_shown
    }

    pub(crate) fn composed(&mut self, text: &str) -> bool {
        if self.recalling.is_searching(&self.input_box) {
            return self.recalling.composed(text, &mut self.input_box);
        }
        let is_edited = self.input_box.composed(text);
        if is_edited {
            self.is_typed();
        }
        is_edited
    }

    // Into the command a search has found, and not what is looked for: the old
    // Flux's rule.
    pub(crate) fn paste(&mut self, text: &str) -> BoxPaste {
        if self.recalling.is_searching(&self.input_box) {
            let _was_walking = self.input_box.keep_what_is_stood_on();
        }
        let did = self.input_box.paste(text);
        if did == BoxPaste::Edited {
            self.completing.stop();
        }
        did
    }

    // To another pane, to the sidebar, or to another window.
    pub(crate) fn loses_the_keyboard(&mut self) {
        self.stop_composing();
        self.completing.stop();
    }

    fn stop_composing(&mut self) {
        let _dropped = self.input_box.stop_composing();
    }

    // All of it, for the shell. The text stays until the shell has it.
    pub(crate) fn submit(&self) -> Sending {
        self.handover.submit(self.input_box.text())
    }

    // The shell took what the box had for it.
    pub(crate) fn is_sent(&mut self, then: Handover) {
        self.handover = then;
        self.ask = Ask::None;
        self.note_who_has_the_keys();
    }

    pub(crate) const fn is_typed_past(&mut self) {
        self.handover.is_typed_past();
    }

    pub(crate) fn shown(&self) -> BoxShown<'_> {
        BoxShown {
            input_box: &self.input_box,
            has_keys: self.has_keys(),
            is_dim: self.keys == Keys::Dim,
            painted: self.beside.painted(),
            offered: self.beside.offered(),
        }
    }

    pub(crate) fn stamp(&mut self, now: Instant) {
        if self.keys == Keys::JustGone {
            self.keys = Keys::GoneSince(now);
        }
        if self.ask == Ask::Wanted {
            self.ask = Ask::DueAt(now + ASK_AFTER);
        }
    }

    pub(crate) fn next_tick(&self) -> Option<Instant> {
        [self.dims_at(), self.asks_at()].into_iter().flatten().min()
    }

    fn dims_at(&self) -> Option<Instant> {
        match self.keys {
            Keys::GoneSince(since) => Some(since + BOX_DIMS_AFTER),
            Keys::Here | Keys::JustGone | Keys::Dim => None,
        }
    }

    const fn asks_at(&self) -> Option<Instant> {
        match self.ask {
            Ask::DueAt(due) => Some(due),
            Ask::None | Ask::Wanted => None,
        }
    }

    pub(crate) fn tick(&mut self, now: Instant) -> Ticked {
        let is_due = |at: Option<Instant>| at.is_some_and(|due| now >= due);
        let dims = is_due(self.dims_at());
        if dims {
            self.keys = Keys::Dim;
        }
        let ask = if is_due(self.asks_at()) {
            self.ask = Ask::None;
            self.handover.ask()
        } else {
            None
        };
        Ticked { ask, dims }
    }
}

fn at_tab<'a>(input_box: &'a InputBox, around: &'a Around) -> BoxAtTab<'a> {
    BoxAtTab {
        text: input_box.text(),
        caret: input_box.caret(),
        around,
    }
}
