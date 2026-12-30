use std::mem;
use std::path::Path;
use std::time::Instant;

use flux_complete::{Around, Look};
use flux_history::History;
use flux_keys::{KeyboardReport, MouseDid, keyboard_report_bytes};
use flux_math::{RowsUp, TerminalSize};
use flux_mux::PaneId;
use flux_paneframe::{BlockId, By, ChangesTold, Latest, Modes, PaneFrame, Screen, Selecting, Spot};

use crate::asks::{Asks, WheelGoes, read};
use crate::branches::BranchRead;
use crate::completion::CompletionFound;
use crate::handover::Sending;
use crate::history::ForHistory;
use crate::pane_box::{PaneBox, Ticked};
use crate::picking::{Offered, Pick};
use crate::program_copies::ProgramCopies;
use crate::scrolling::Scrolling;
use crate::shell::{EngineShell, Sent};
use crate::told::Told;
use crate::typing::{NewInPane, ReadBy, Typed, Typing};
use crate::wheel_arrows::WheelArrows;

pub(crate) mod blocks;
mod mouse;
pub(crate) mod picks;
mod typed;

// What only a pane with a shell has, as one value: the shell,
// whether it has ended, what its program last asked for and what its
// marks last told of it, a program's title among that. What such a pane
// comes to have besides is a field here, and a thing with a state of its
// own a type of its own, as the box is.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact of the shell, the view, or the first prompt"
)]
#[derive(Debug)]
pub(crate) struct PaneShell {
    pane: PaneId,
    shell: Box<dyn EngineShell>,
    // As it was last told: the layout's, and how much taller the box is.
    size: TerminalSize,
    ended: bool,
    // As the last take gave it: a key is turned into bytes by this,
    // with nothing asked of the shell, which may be busy.
    modes: Modes,
    told: Told,
    // The wheel as arrows, for a program on the alternate screen.
    arrows: WheelArrows,
    // Whether the wheel has turned the view since it was last put
    // at rest. It is not whether the view is away from its rest,
    // which only the shell knows and may be busy to say: it is what
    // lets a key typed with no wheel turned ask the shell nothing.
    // The view may be at rest with this still set (turned back
    // down, or its lines wiped), and is then told to rest once
    // more, which moves nothing.
    wheel_turned: bool,
    // Whether anything was selected of its output and not ended since: only
    // the shell knows whether its text is there still.
    selects: bool,
    // The block picked out, as the last frame said (`picks.rs`).
    picked: Option<BlockId>,
    // The cell the program was last told the mouse is over, where it is
    // told of that.
    mouse_at: Option<(u16, u16)>,
    pane_box: PaneBox,
    // As the last frame said: a take with none keeps this, so a live
    // hidden line with nothing shown is no question.
    shell_wrote: bool,
    // Tab was pressed before the shell said its folder.
    waits_to_tab: bool,
    // Until it is asked for.
    for_history: ForHistory,
    copies: ProgramCopies,
}

// A shell owes a frame at its first take and at the take after a
// new size in cells. One that gives none broke that, and it is said
// here, where what it is and whose it is are known: whoever keeps
// the frame keeps the one it had and says nothing.
impl PaneShell {
    // `size` is the one the shell was made at.
    pub(crate) fn start(
        pane: PaneId,
        shell: Box<dyn EngineShell>,
        size: TerminalSize,
    ) -> (Self, Option<PaneFrame>) {
        let keys = shell.line_keys();
        let mut started = Self {
            pane,
            shell,
            size,
            ended: false,
            modes: Modes::default(),
            told: Told::nothing(pane),
            arrows: WheelArrows::default(),
            wheel_turned: false,
            selects: false,
            picked: None,
            mouse_at: None,
            pane_box: PaneBox::new(pane, keys),
            shell_wrote: false,
            waits_to_tab: false,
            for_history: ForHistory::default(),
            copies: ProgramCopies::new(pane),
        };
        let first = started.take();
        if first.is_none() {
            log::error!(
                "the shell made for {pane:?} gave no frame at its first take: \
                 the pane is drawn empty"
            );
        }
        (started, first)
    }

    // `was` is the size it had. A size that differs from it in a
    // cell's pixels alone (the window moved to a screen of another
    // scale, where the pane holds as many cells as before) changes
    // no row, so no frame is owed, and a real shell gives none
    // (`flux-terminal`'s `Terminal::resize`). One given all the
    // same is kept.
    pub(crate) fn resize(&mut self, size: TerminalSize, was: TerminalSize) -> Option<PaneFrame> {
        self.size = self.pane_box.fitted(size);
        self.shell.resize(self.size);
        let frame = self.take();
        if frame.is_none() && size.grid != was.grid {
            log::error!(
                "the shell of {:?}, told it is {:?}, gave no frame at the take after: \
                 the pane keeps the frame it had",
                self.pane,
                size.grid
            );
        }
        frame
    }

    pub(crate) fn show(&mut self, shown: bool) {
        self.told.show(shown);
        self.shell.show(shown);
    }

    // The box has another height as soon as it has other rows, told by the way
    // its pane's heights are: the program's size is as it was, and it is told
    // nothing. True where the shell was told one, and its frame is then to be
    // taken again.
    fn fits_the_box(&mut self) -> bool {
        let fitted = self.pane_box.fitted(self.size);
        let is_new = fitted != self.size;
        if is_new {
            self.size = fitted;
            self.shell.resize(fitted);
        }
        is_new
    }

    // What the shell says may leave the box with other rows: the line it took
    // goes, and one it hands back comes.
    pub(crate) fn take(&mut self) -> Option<PaneFrame> {
        let mut frame = self.take_once();
        while self.fits_the_box() {
            frame = self.take_once().or(frame);
        }
        frame
    }

    // The one place a `Latest` is taken apart, with every field
    // named: a field it gains (what happened since the last take)
    // stops the build here, so nothing that is given once is dropped
    // unseen. No frame is the shell saying its screen shows what its
    // last frame did.
    fn take_once(&mut self) -> Option<PaneFrame> {
        let Latest {
            frame,
            ended,
            modes,
            facts,
            replies,
            started,
            names,
            copies,
        } = self.shell.latest();
        if ended && !mem::replace(&mut self.ended, true) {
            self.shell_ended();
            self.copies.shell_ended();
        }
        self.modes = modes;
        if let Some(names) = names {
            self.pane_box.names_are(names.as_bytes());
        }
        if let Some(frame) = &frame {
            self.shell_wrote = frame
                .rows()
                .iter()
                .any(|row| row.cells().iter().any(|cell| !cell.is_blank()));
        }
        self.pane_box.learn(
            &facts,
            replies,
            self.shell.signs().asks_for_a_line,
            self.shell_wrote,
        );
        self.told.learn(facts);
        self.for_history.started.extend(started);
        self.copies.asked(copies);
        if let Some(frame) = &frame {
            self.picked = frame.picked();
        }
        if let Some(sending) = self.pane_box.submit_that_waited() {
            let _said_in_the_log = self.hand_over(sending);
        }
        frame
    }

    pub(crate) fn branch_is(&mut self, read: BranchRead) -> Option<PaneFrame> {
        self.shell.branch_is(read.told);
        self.take()
    }

    // The strip at the window's foot says it of the prompt that waits, and
    // the prompt keeps it for its header.
    pub(crate) fn changes_are(&mut self, told: ChangesTold) -> (bool, Option<PaneFrame>) {
        let on_the_strip = self.told.changes_are(&told);
        self.shell.changes_are(told);
        (on_the_strip, self.take())
    }

    pub(crate) fn for_history(&mut self, asked: &mut ForHistory) {
        let mut its = mem::take(&mut self.for_history);
        asked.started.append(&mut its.started);
        asked.walk_began |= its.walk_began;
    }

    // Said once, by the pane's id and nothing of what it printed.
    // Nothing is closed here: a take may come at any moment, and
    // the mux is changed only where the panes are kept, which asks
    // `ended` of every pane.
    fn shell_ended(&self) {
        log::info!("the shell of {:?} has ended", self.pane);
    }

    pub(crate) const fn copies(&self) -> &ProgramCopies {
        &self.copies
    }

    pub(crate) const fn copies_mut(&mut self) -> &mut ProgramCopies {
        &mut self.copies
    }

    pub(crate) const fn told(&self) -> &Told {
        &self.told
    }

    // Its program drew over the whole of it, as vim and less do, and has
    // no prompt.
    pub(crate) const fn has_the_whole_screen(&self) -> bool {
        matches!(self.modes.in_front, Screen::Alternate)
    }

    pub(crate) const fn told_mut(&mut self) -> &mut Told {
        &mut self.told
    }

    pub(crate) const fn pane_box(&self) -> &PaneBox {
        &self.pane_box
    }

    pub(crate) fn stamp(&mut self, now: Instant) {
        self.told.run_time.stamp(now);
        self.pane_box.stamp(now);
        if self.told.quiet.is_new() {
            self.told.quiet.stamp(now, self.shell.signs().reads);
        }
    }

    // True when its tab's row says another thing: its command went quiet,
    // or wrote again.
    pub(crate) fn look_for_quiet(&mut self, now: Instant) -> bool {
        self.told.quiet.is_due(now) && {
            let signs = self.shell.signs();
            self.told.look(now, signs)
        }
    }

    // True when the box is drawn another way.
    pub(crate) fn tick_the_box(&mut self, now: Instant) -> bool {
        let Ticked { ask, dims } = self.pane_box.tick(now);
        if let Some(ask) = ask {
            let _said_in_the_log = self.hand_over(ask);
        }
        dims
    }

    // As the last take said. A shell that has ended stays so.
    pub(crate) const fn ended(&self) -> bool {
        self.ended
    }

    // What is given back is what the pane then shows, where that is new.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> Typed<NewInPane> {
        typed::type_in(self, typing)
    }

    // Where a path in the box may be named from, and what Tab offers of it.
    fn around(&self, by: ReadBy<'_>) -> Around {
        Around {
            home: by.home.map(Path::to_path_buf),
            panes: self.told.folder().map(Path::to_path_buf),
            hidden_too: by.rules.offers_hidden,
        }
    }

    pub(crate) fn looks_beside(&mut self, history: &History, by: ReadBy<'_>) -> bool {
        let around = self.around(by);
        let colored = by.rules.colors_the_line;
        self.pane_box.looks_beside(&around, history, colored)
    }

    pub(crate) const fn pane_box_mut(&mut self) -> &mut PaneBox {
        &mut self.pane_box
    }

    pub(crate) fn edit_the_box(&mut self, edit: impl FnOnce(&mut PaneBox) -> bool) -> NewInPane {
        let edited = edit(&mut self.pane_box);
        typed::completed(self, edited)
    }

    pub(crate) fn select(&mut self, what: Selecting) -> Option<PaneFrame> {
        let ends = what == Selecting::Ends;
        if ends && !self.selects {
            return None;
        }
        let by_character = matches!(
            what,
            Selecting::Begins {
                by: By::Character,
                ..
            }
        );
        // Nothing is marked by a press alone.
        let shows_none = by_character && !self.selects;
        self.selects = !ends;
        self.shell.select(what);
        if shows_none { None } else { self.take() }
    }

    pub(crate) const fn selects(&self) -> bool {
        self.selects
    }

    pub(crate) fn selected_text(&self) -> Option<String> {
        if self.selects {
            self.shell.selected_text()
        } else {
            None
        }
    }

    pub(crate) fn scroll_the_selection(&mut self, by: RowsUp, to: Spot) -> Option<PaneFrame> {
        self.wheel_turned = true;
        self.shell.scroll(by);
        self.shell.select(Selecting::GoesTo(to));
        self.take()
    }

    // A press on a row of the menu that is open over its box.
    pub(crate) fn pick_in_the_menu(&mut self, index: usize) -> NewInPane {
        typed::picked(self, index)
    }

    pub(crate) fn completion_to_ask(&mut self) -> Option<(u64, Look)> {
        self.pane_box.completion_to_ask()
    }

    pub(crate) fn tab_that_waited(&mut self, by: ReadBy<'_>) -> NewInPane {
        typed::tab_that_waited(self, by)
    }

    pub(crate) fn completion_is(
        &mut self,
        found: &CompletionFound,
        by: ReadBy<'_>,
    ) -> Offered<NewInPane> {
        typed::answered(self, found, by)
    }

    // A press on a button of the strip at the window's foot.
    pub(crate) fn offer(&mut self, pick: Pick, by: ReadBy<'_>) -> Offered<NewInPane> {
        typed::offer(self, pick, by)
    }

    fn hand_over(&mut self, sending: Sending) -> Sent {
        let sent = self.send(sending.bytes);
        if sent == Sent::Taken {
            self.pane_box.is_sent(sending.then);
        }
        sent
    }

    // The keyboard gained or lost is told the shell's program where
    // it asked to be told, which is asked of the shell now, with a
    // take, as a paste asks. It is no typing: the view stays where
    // it is, and what became of the send is the log's alone. The
    // frame given back is what the take found written, if anything.
    // Where the take found the shell ended, there is no program to
    // tell: its pane is closed by the keep this is part of.
    pub(crate) fn report_keyboard(&mut self, report: KeyboardReport) -> Option<PaneFrame> {
        let written = self.take();
        if report == KeyboardReport::Lost {
            self.pane_box.loses_the_keyboard();
        }
        let fitted = if self.fits_the_box() {
            self.take()
        } else {
            None
        };
        if read(self.modes).focus_reports && !self.ended {
            let _said_in_the_log = self.send_past_the_box(keyboard_report_bytes(report).to_vec());
        }
        fitted.or(written)
    }

    // A turn of the wheel over the pane, which goes by what the
    // program has asked. That is asked of the shell now, with a
    // take, and not read as the last take left it: a wheel keeps
    // turning a moment after the hand has left it, and a turn that
    // comes once `less` has gone, with news of that still on its
    // way, would else be sent as arrows to the shell's prompt.
    //
    // The frame given back is what the pane then shows, where that
    // is new: the view moved, which only a view of the main screen
    // does, or what the take found written.
    pub(crate) fn scroll(&mut self, scrolling: Scrolling) -> Option<PaneFrame> {
        let written = self.take();
        let Asks { keys, wheel, .. } = read(self.modes);
        let moved = match wheel {
            WheelGoes::ThroughTheLinesKept => {
                self.arrows.forget();
                self.wheel_turned = true;
                self.shell.scroll(scrolling.by);
                self.take()
            }
            // Never arrows, which would move a cursor the program
            // means the wheel to leave alone.
            WheelGoes::ToTheProgramAsTheMouse => {
                mouse::wheel(self, scrolling);
                None
            }
            WheelGoes::Nowhere => {
                self.arrows.forget();
                None
            }
            WheelGoes::ToTheProgramAsArrows => {
                let bytes = self.arrows.bytes(scrolling, keys);
                if !bytes.is_empty() {
                    let _said_in_the_log = self.send_past_the_box(bytes);
                }
                None
            }
        };
        moved.or(written)
    }

    // What the mouse did over its rows: whether that is its program's,
    // and what the pane then shows, where that is new.
    pub(crate) fn mouse(&mut self, did: MouseDid, at: Option<Spot>) -> (bool, Option<PaneFrame>) {
        mouse::tell(self, did, at)
    }

    fn send_past_the_box(&mut self, bytes: Vec<u8>) -> Sent {
        let sent = self.send(bytes);
        if sent == Sent::Taken {
            self.pane_box.is_typed_past();
        }
        sent
    }

    // Nothing is said of what is sent, at any level: it is what the
    // person typed, or pasted. A shell that has ended is not held
    // back from here: its pane is closed in the change that learns
    // of the end, so nothing is typed to it after, and what a
    // session is sent once its writing has ended it drops by
    // itself.
    fn send(&mut self, bytes: Vec<u8>) -> Sent {
        self.told.quiet.typed();
        self.shell.send(bytes)
    }
}
