use std::mem;
use std::time::Instant;

use flux_keys::{KeyboardReport, key_bytes, keyboard_report_bytes, paste_bytes, paths_as_typed};
use flux_math::TerminalSize;
use flux_mux::PaneId;
use flux_paneframe::{HiddenBytes, Latest, Modes, PaneFrame};
use flux_views::BoxKey;

use crate::asks::{Asks, WheelGoes, read};
use crate::branches::BranchRead;
use crate::handover::Sending;
use crate::history::ForHistory;
use crate::pane_box::{PaneBox, Ticked};
use crate::scrolling::Scrolling;
use crate::shell::{EngineShell, Sent};
use crate::told::Told;
use crate::typing::{NewInPane, Outcome, Pasted, Typed, Typing, in_the_box, with_the_box};
use crate::wheel_arrows::WheelArrows;

// What only a pane with a shell has, as one value: the shell,
// whether it has ended, what its program last asked for and what its
// marks last told of it, a program's title among that. What such a pane
// comes to have besides is a field here, and a thing with a state of its
// own a type of its own, as the box is.
#[derive(Debug)]
pub(crate) struct PaneShell {
    pane: PaneId,
    shell: Box<dyn EngineShell>,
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
    pane_box: PaneBox,
    // For the history, until it is asked for.
    started: Vec<HiddenBytes>,
    walk_began: bool,
}

// A shell owes a frame at its first take and at the take after a
// new size in cells. One that gives none broke that, and it is said
// here, where what it is and whose it is are known: whoever keeps
// the frame keeps the one it had and says nothing.
impl PaneShell {
    pub(crate) fn start(pane: PaneId, shell: Box<dyn EngineShell>) -> (Self, Option<PaneFrame>) {
        let mut started = Self {
            pane,
            shell,
            ended: false,
            modes: Modes::default(),
            told: Told::nothing(pane),
            arrows: WheelArrows::default(),
            wheel_turned: false,
            pane_box: PaneBox::new(pane),
            started: Vec::new(),
            walk_began: false,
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
        self.shell.resize(size);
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

    // The one place a `Latest` is taken apart, with every field
    // named: a field it gains (what happened since the last take)
    // stops the build here, so nothing that is given once is dropped
    // unseen. No frame is the shell saying its screen shows what its
    // last frame did.
    pub(crate) fn take(&mut self) -> Option<PaneFrame> {
        let Latest {
            frame,
            ended,
            modes,
            facts,
            replies,
            started,
        } = self.shell.latest();
        if ended && !mem::replace(&mut self.ended, true) {
            self.shell_ended();
        }
        self.modes = modes;
        self.pane_box.learn(&facts, replies);
        self.told.learn(facts);
        self.started.extend(started);
        frame
    }

    pub(crate) fn branch_is(&mut self, read: BranchRead) -> Option<PaneFrame> {
        self.shell.branch_is(read.told);
        self.take()
    }

    pub(crate) fn for_history(&mut self, asked: &mut ForHistory) {
        asked.started.append(&mut self.started);
        asked.walk_began |= mem::take(&mut self.walk_began);
    }

    // Said once, by the pane's id and nothing of what it printed.
    // Nothing is closed here: a take may come at any moment, and
    // the mux is changed only where the panes are kept, which asks
    // `ended` of every pane.
    fn shell_ended(&self) {
        log::info!("the shell of {:?} has ended", self.pane);
    }

    pub(crate) const fn told(&self) -> &Told {
        &self.told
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

    // What is typed goes to the pane's box while that has the keys, and else
    // is sent the shell's program. What is given back is what the pane then
    // shows, where that is new: what is sent puts the view at rest. What the
    // shell echoes comes back as news of it, and is no part of this.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> Typed<NewInPane> {
        match typing {
            Typing::Paste(pasted) => self.paste(pasted),
            _ if self.pane_box.has_keys() => self.type_in_the_box(typing),
            // What a key sends is the encoder's to say, by what the
            // program asked: nothing above this knows what Enter
            // sends.
            Typing::Key {
                key,
                held,
                keyboard,
                ..
            } => match key_bytes(key, held, keyboard, read(self.modes).keys) {
                Some(bytes) => self.typed(bytes),
                None => Typed::nothing(),
            },
            Typing::Composed(composed) => self.typed(composed.text.as_bytes().to_vec()),
            // Text still being put together is not shown at a program's
            // cursor yet, and none of it is its shell's: the method sends
            // what it made as text composed, and the keys it took
            // are not sent as keys at all.
            Typing::Composing(_) => Typed::nothing(),
        }
    }

    // An Enter hands the shell the line, and the keys are the program's from
    // then on. What the box has no use for is no key of the program's: it
    // reads none now.
    fn type_in_the_box(&mut self, typing: Typing<'_>) -> Typed<NewInPane> {
        let edited = match typing {
            Typing::Key {
                key, held, history, ..
            } => match self.pane_box.key(key, held, history) {
                BoxKey::Edited => true,
                BoxKey::Nothing => false,
                BoxKey::WalkBegins { is_edited } => {
                    self.walk_began = true;
                    is_edited
                }
                BoxKey::Submit => return self.submit(),
                BoxKey::ToTheShell(byte) => {
                    return with_the_box(self.typed_by(|pane| pane.send(vec![byte])));
                }
            },
            Typing::Composing(composing) => self.pane_box.compose(composing),
            Typing::Composed(composed) => self.pane_box.composed(&composed.text),
            Typing::Paste(pasted) => return self.paste(pasted),
        };
        in_the_box(edited)
    }

    fn submit(&mut self) -> Typed<NewInPane> {
        let line = self.pane_box.submit();
        // Its caret goes.
        with_the_box(self.typed_by(|pane| pane.hand_over(line)))
    }

    fn hand_over(&mut self, sending: Sending) -> Sent {
        let sent = self.send(sending.bytes);
        if sent == Sent::Taken {
            self.pane_box.is_sent(sending.then);
        }
        sent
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
    fn paste(&mut self, pasted: Pasted<'_>) -> Typed<NewInPane> {
        let written = self.take();
        let (text, left_out) = match pasted {
            Pasted::Text(text) => (text.to_owned(), 0),
            Pasted::Files(files) => {
                let paths = paths_as_typed(files);
                (paths.text, paths.left_out)
            }
        };
        let typed = if self.pane_box.has_keys() {
            in_the_box(self.pane_box.paste(&text))
        } else {
            let marked = read(self.modes).marked_paste;
            self.typed(paste_bytes(&text, marked))
        };
        let outcome = match typed.outcome {
            Outcome::Refused => Outcome::Refused,
            _ if left_out > 0 => Outcome::NamesLeftOut,
            other => other,
        };
        Typed { outcome, ..typed }.map(|new| NewInPane {
            frame: new.frame.or(written),
            ..new
        })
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
            self.pane_box.stop_composing();
        }
        if read(self.modes).focus_reports && !self.ended {
            let _said_in_the_log = self.send_past_the_box(keyboard_report_bytes(report).to_vec());
        }
        written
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
    fn typed(&mut self, bytes: Vec<u8>) -> Typed<NewInPane> {
        if bytes.is_empty() {
            return Typed::nothing();
        }
        self.typed_by(|pane| pane.send_past_the_box(bytes))
    }

    fn typed_by(&mut self, send: impl FnOnce(&mut Self) -> Sent) -> Typed<NewInPane> {
        let rested = mem::take(&mut self.wheel_turned);
        if rested {
            self.shell.rest();
        }
        let outcome = match send(self) {
            Sent::Taken => Outcome::Taken,
            Sent::Refused => Outcome::Refused,
        };
        Typed {
            new: NewInPane {
                frame: if rested { self.take() } else { None },
                in_the_box: false,
            },
            outcome,
        }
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
            // The program asked to be told of the mouse, and a turn
            // of the wheel is its to hear as a mouse report: the
            // step that reports the mouse (T6b) sends it from here.
            // Until then it is sent nothing, and never arrows,
            // which would move a cursor the program means the wheel
            // to leave alone.
            WheelGoes::ToTheProgramAsTheMouse | WheelGoes::Nowhere => {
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
        self.shell.send(bytes)
    }
}
