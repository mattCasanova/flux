use std::ffi::OsStr;
use std::mem;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use flux_keys::{
    Asked, KeyboardReport, key_bytes, keyboard_report_bytes, paste_bytes, paths_as_typed,
};
use flux_math::TerminalSize;
use flux_mux::PaneId;
use flux_paneframe::{Facts, HiddenBytes, Latest, Modes, PaneFrame, Screen};

use crate::run_time::RunTime;
use crate::scrolling::Scrolling;
use crate::shell::{EngineShell, Sent};
use crate::typing::{Outcome, Pasted, Typed, Typing};
use crate::wheel_arrows::WheelArrows;

// What only a pane with a shell has, as one value: the shell,
// whether it has ended, what its program last asked for and what its
// marks last told of it. What such a pane comes to have besides (a
// title) is a field here. Its input box will not be: that is a type
// of its own, with its own state, which this one owns.
#[derive(Debug)]
pub(crate) struct PaneShell {
    pane: PaneId,
    shell: Box<dyn EngineShell>,
    ended: bool,
    // As the last take gave it: a key is turned into bytes by this,
    // with nothing asked of the shell, which may be busy.
    modes: Modes,
    // As the last take gave them.
    facts: Facts,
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
    run_time: RunTime,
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
            facts: Facts::NONE,
            arrows: WheelArrows::default(),
            wheel_turned: false,
            run_time: RunTime::default(),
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
            facts,
        } = self.shell.latest();
        if ended && !mem::replace(&mut self.ended, true) {
            self.shell_ended();
        }
        self.modes = modes;
        self.learn(facts);
        frame
    }

    fn learn(&mut self, facts: Facts) {
        self.run_time.seen(facts.running);
        let was = mem::replace(&mut self.facts, facts);
        // `flux-marks` reads no such folder. None is not one: the shell
        // has said none, or its mark was broken, which the log has.
        if self.facts.folder != was.folder && self.facts.folder.is_some() && self.folder().is_none()
        {
            log::error!(
                "the shell of {:?} says it is in a folder that is not named from the root: the pane keeps the one it had",
                self.pane
            );
        }
    }

    // Where the shell last said it is. The disk is asked nothing, and the
    // folder may have gone since: a shell started in it then starts in
    // the home folder (`shell_sessions.rs`).
    pub(crate) fn folder(&self) -> Option<&Path> {
        let said = self.facts.folder.as_ref().map(HiddenBytes::as_bytes);
        said.map(|bytes| Path::new(OsStr::from_bytes(bytes)))
            .filter(|folder| folder.is_absolute())
    }

    // Said once, by the pane's id and nothing of what it printed.
    // Nothing is closed here: a take may come at any moment, and
    // the mux is changed only where the panes are kept, which asks
    // `ended` of every pane.
    fn shell_ended(&self) {
        log::info!("the shell of {:?} has ended", self.pane);
    }

    pub(crate) const fn run_time(&self) -> &RunTime {
        &self.run_time
    }

    pub(crate) const fn run_time_mut(&mut self) -> &mut RunTime {
        &mut self.run_time
    }

    // As the last take said. A shell that has ended stays so.
    pub(crate) const fn ended(&self) -> bool {
        self.ended
    }

    // What is typed is sent the shell's program, and the frame
    // given back is what the pane then shows, where that is new:
    // typing puts the view at rest. What the shell echoes comes
    // back as news of it, and is no part of this.
    pub(crate) fn type_in(&mut self, typing: Typing<'_>) -> Typed<Option<PaneFrame>> {
        match typing {
            // What a key sends is the encoder's to say, by what the
            // program asked: nothing above this knows what Enter
            // sends.
            Typing::Key {
                key,
                held,
                keyboard,
            } => match key_bytes(key, held, keyboard, read(self.modes).keys) {
                Some(bytes) => self.typed(bytes),
                None => Typed::nothing(),
            },
            Typing::Composed(composed) => self.typed(composed.text.as_bytes().to_vec()),
            Typing::Paste(pasted) => self.paste(pasted),
            // Text still being put together is not a pane's to show
            // yet, and none of it is its shell's: the method sends
            // what it made as text composed, and the keys it took
            // are not sent as keys at all. The step that draws a
            // pane's cursor draws this text at it, from here, and
            // says then that what is drawn changed.
            Typing::Composing(_) => Typed::nothing(),
        }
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
    // the marks too.
    fn paste(&mut self, pasted: Pasted<'_>) -> Typed<Option<PaneFrame>> {
        let written = self.take();
        let marked = read(self.modes).marked_paste;
        let typed = match pasted {
            Pasted::Text(text) => self.typed(paste_bytes(text, marked)),
            Pasted::Files(files) => {
                let paths = paths_as_typed(files);
                let typed = self.typed(paste_bytes(&paths.text, marked));
                let outcome = match typed.outcome {
                    Outcome::Refused => Outcome::Refused,
                    _ if paths.left_out > 0 => Outcome::NamesLeftOut,
                    other => other,
                };
                Typed { outcome, ..typed }
            }
        };
        typed.map(|rested| rested.or(written))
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
        if read(self.modes).focus_reports && !self.ended {
            let _said_in_the_log = self.send(keyboard_report_bytes(report).to_vec());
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
    fn typed(&mut self, bytes: Vec<u8>) -> Typed<Option<PaneFrame>> {
        if bytes.is_empty() {
            return Typed::nothing();
        }
        let rested = mem::take(&mut self.wheel_turned);
        if rested {
            self.shell.rest();
        }
        let outcome = match self.send(bytes) {
            Sent::Taken => Outcome::Taken,
            Sent::Refused => Outcome::Refused,
        };
        Typed {
            new: if rested { self.take() } else { None },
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
                    let _said_in_the_log = self.send(bytes);
                }
                None
            }
        };
        moved.or(written)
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

// Where a turn of the wheel over a pane goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WheelGoes {
    // The main screen is in front: the view goes through the lines
    // kept above it, whatever the program asked of the mouse.
    ThroughTheLinesKept,
    // The alternate screen keeps no lines. Its program asked to be
    // told of the mouse.
    ToTheProgramAsTheMouse,
    // It asked for no mouse, and the wheel is the arrows that move
    // it, which is so until a program says otherwise (mode 1007).
    ToTheProgramAsArrows,
    // It asked for no mouse and for no arrows.
    Nowhere,
}

// What a program asked, as what is made of it here: what a key is
// turned into bytes by, where the wheel goes, whether a paste goes
// in its marks, and whether the program is told of the keyboard
// gained and lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asks {
    keys: Asked,
    wheel: WheelGoes,
    marked_paste: bool,
    focus_reports: bool,
}

// Every field of `Modes` is named, so one it gains stops the build
// here.
const fn read(modes: Modes) -> Asks {
    let Modes {
        app_cursor,
        in_front,
        mouse_reports,
        alternate_scroll,
        bracketed_paste,
        focus_reports,
    } = modes;
    let keys = Asked {
        app_cursor,
        // The Kitty protocol's three stay off until the screen lets
        // a program turn them on (step T6c): until then a program
        // that asks whether Flux speaks it gets no answer, and sends
        // none of this.
        tell_apart: false,
        all_keys: false,
        with_text: false,
    };
    let wheel = match (in_front, mouse_reports, alternate_scroll) {
        (Screen::Main, _, _) => WheelGoes::ThroughTheLinesKept,
        (Screen::Alternate, true, _) => WheelGoes::ToTheProgramAsTheMouse,
        (Screen::Alternate, false, true) => WheelGoes::ToTheProgramAsArrows,
        (Screen::Alternate, false, false) => WheelGoes::Nowhere,
    };
    Asks {
        keys,
        wheel,
        marked_paste: bracketed_paste,
        focus_reports,
    }
}
