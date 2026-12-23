use std::mem;

use flux_keys::{Asked, key_bytes};
use flux_math::TerminalSize;
use flux_mux::PaneId;
use flux_paneframe::{Latest, Modes, PaneFrame};

use crate::shell::EngineShell;
use crate::typing::Typing;

// What only a pane with a shell has, as one value: the shell,
// whether it has ended, and what its program last asked for. What
// such a pane comes to have besides (a title, a place scrolled to)
// is a field here. Its input box will not be: that is a type of its
// own, with its own state, which this one owns.
#[derive(Debug)]
pub(crate) struct PaneShell {
    pane: PaneId,
    shell: Box<dyn EngineShell>,
    ended: bool,
    // As the last take gave it: a key is turned into bytes by this,
    // with nothing asked of the shell, which may be busy.
    modes: Modes,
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
        };
        let first = started.take();
        if first.is_none() {
            log::error!(
                "the shell made for {pane:?} gave no frame at its first take: the pane is drawn empty"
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
                "the shell of {:?}, told it is {:?}, gave no frame at the take after: the pane keeps the frame it had",
                self.pane,
                size.grid
            );
        }
        frame
    }

    pub(crate) fn show(&mut self, shown: bool) {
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
        } = self.shell.latest();
        if ended && !mem::replace(&mut self.ended, true) {
            self.shell_ended();
        }
        self.modes = modes;
        frame
    }

    // Said once, by the pane's id and nothing of what it printed.
    // Nothing is closed here: a take may come at any moment, and
    // the mux is changed only where the panes are kept, which asks
    // `ended` of every pane.
    fn shell_ended(&self) {
        log::info!("the shell of {:?} has ended", self.pane);
    }

    // As the last take said. A shell that has ended stays so.
    pub(crate) const fn ended(&self) -> bool {
        self.ended
    }

    // True when what is drawn changed, which nothing typed to a
    // shell does by itself today: what the shell echoes comes back
    // as news of it.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> bool {
        match typing {
            // What a key sends is the encoder's to say, by what the
            // program asked: nothing above this knows what Enter
            // sends.
            Typing::Key {
                key,
                held,
                keyboard,
            } => {
                if let Some(bytes) = key_bytes(key, held, keyboard, asked(self.modes)) {
                    self.send(bytes);
                }
                false
            }
            Typing::Composed(composed) => {
                if !composed.text.is_empty() {
                    self.send(composed.text.as_bytes().to_vec());
                }
                false
            }
            // Text still being put together is not a pane's to show
            // yet, and none of it is its shell's: the method sends
            // what it made as text composed, and the keys it took
            // are not sent as keys at all. The step that draws a
            // pane's cursor draws this text at it, from here, and
            // says then that what is drawn changed.
            Typing::Composing(_) => false,
        }
    }

    // Nothing is said of what is sent, at any level: it is what the
    // person typed. A shell that has ended is not held back from
    // here: its pane is closed in the change that learns of the
    // end, so nothing is typed to it after, and what a session is
    // sent once its writing has ended it drops by itself.
    fn send(&mut self, bytes: Vec<u8>) {
        self.shell.send(bytes);
    }
}

// Every field of `Modes` is named, so one it gains stops the build
// here.
const fn asked(modes: Modes) -> Asked {
    let Modes { app_cursor } = modes;
    Asked {
        app_cursor,
        // The Kitty protocol's three stay off until the screen lets
        // a program turn them on (step T6c): until then a program
        // that asks whether Flux speaks it gets no answer, and sends
        // none of this.
        tell_apart: false,
        all_keys: false,
        with_text: false,
    }
}
