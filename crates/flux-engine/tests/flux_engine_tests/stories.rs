// Stories: Flux used as a person uses it, across more than one run,
// against real files. A start here is the one `run` makes
// (`Settled::read`, `start_on`): the settings folder is read, the
// threads are started, the files are written and watched. Only the
// window, the renderer and the clock are stand-ins, and the folders are
// made for the test, so nothing of the person's own is read.
//
// Each story waits for news up to a deadline: none sleeps for a while
// and hopes.

#![expect(
    clippy::significant_drop_tightening,
    reason = "a story's home holds its turn, which is let go only when the story is over"
)]

use std::cell::{Cell, RefCell};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use flux_config::Config;
use flux_drawlist::DrawList;
use flux_engine::{Engine, Parts, Settled, ShellToStart, Surroundings, Wake, start_on};
use flux_input::{Button, Input, Modifiers, Press};
use flux_keys::Action;
use flux_math::{PixelSize, Point, Size};
use flux_testdir::Scratch;
use flux_window::{App as _, WindowConfig, WindowFrame};

use crate::drive::{chord_of, key_of};
use crate::fakes::{Asked, FakeClock, FakeRenderer, FakeWindow, WindowRecord};

mod session;
mod settings_file;
mod window_as_left;

// Far longer than a thread takes to write a file: only word that never
// comes waits this long.
const DEADLINE: Duration = Duration::from_secs(20);
const SETTINGS: &str = "config/config.toml";
const SHELL: &str = "shell-for-the-story";
// Longer than the settings file goes unlooked at.
const TO_THE_NEXT_LOOK: Duration = Duration::from_secs(2);
// As long as one look at a file takes, and more.
const A_LOOK: Duration = Duration::from_millis(200);
// Where the system puts a window that asks for no place.
const SYSTEMS_PLACE: Point = Point::new(120.0, 90.0);

// The folders of one person's Flux, which outlive each run of it.
// One story at a time. Each starts real shells, and a child between its
// fork and its exec holds a copy of every file its process has open. The
// lock on the tabs that a Flux of another story let go at its quit would
// be among them, and that story's next start would find the tabs held by
// "another Flux". A real Flux that quits is a process that ends, and here
// every Flux of every story is in one.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub(crate) struct Home {
    scratch: Scratch,
    #[expect(
        dead_code,
        reason = "held for its drop, which lets the next story start"
    )]
    alone: MutexGuard<'static, ()>,
}

impl Home {
    // Of a person who has never started Flux: no settings file, and
    // nothing kept.
    #[expect(
        clippy::disallowed_methods,
        reason = "the lock holds no value for a story that failed to leave half-changed"
    )]
    pub(crate) fn new() -> Self {
        let alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let scratch = Scratch::for_this_test(&[]);
        // The log, which `run` starts first, makes Flux's state folder.
        for made in ["state", "home"] {
            std::fs::create_dir_all(scratch.path().join(made))
                .unwrap_or_else(|error| panic!("{made}: {error}"));
        }
        let home = Self { scratch, alone };
        home.write_its_shell();
        home
    }

    // Every pane starts this and never the person's own shell. A shell is
    // handed the environment Flux has, which here is the test's: the
    // script sets a home made for the story, takes out what names a file
    // to read at the start, and becomes `/bin/sh`.
    fn write_its_shell(&self) {
        let home = self.folder("home");
        let home = home
            .to_str()
            .unwrap_or_else(|| panic!("a folder whose name is not text"));
        assert!(!home.contains('\''), "{home} cannot be quoted");
        let script = format!(
            "#!/bin/sh\n\
             HOME='{home}'; export HOME\n\
             PS1='story> '; export PS1\n\
             HISTFILE=/dev/null; export HISTFILE\n\
             unset ENV BASH_ENV PROMPT_COMMAND\n\
             cd \"$HOME\" && exec /bin/sh\n"
        );
        let file = self.folder(SHELL);
        let written = std::fs::write(&file, script)
            .and_then(|()| std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)));
        written.unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    }

    fn folder(&self, name: &str) -> PathBuf {
        self.scratch.path().join(name)
    }

    // The settings file's text, to the letter.
    pub(crate) fn settings_text(&self) -> String {
        let file = self.folder(SETTINGS);
        std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()))
    }

    // What the settings file says now, as a start would read it.
    pub(crate) fn settings(&self) -> Config {
        match flux_config::read(&self.folder(SETTINGS)) {
            Ok(Some(loaded)) => loaded.config,
            Ok(None) => panic!("there is no settings file"),
            Err(error) => panic!("{error}"),
        }
    }

    // Of a person who wrote a settings file before the first start.
    pub(crate) fn with_settings(text: &str) -> Self {
        let home = Self::new();
        std::fs::create_dir_all(home.folder("config")).unwrap_or_else(|error| panic!("{error}"));
        home.save_settings(text);
        home
    }

    // A person saves the settings file with other text in it. In one
    // step, as an editor saves: Flux never reads half a file.
    pub(crate) fn save_settings(&self, text: &str) {
        let file = self.folder(SETTINGS);
        let beside = self.folder("config/config.toml.saving");
        let saved = std::fs::write(&beside, text).and_then(|()| std::fs::rename(&beside, &file));
        saved.unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    }

    // Flux started, as `run` starts it, and its window opened as it asks.
    pub(crate) fn start(&self) -> Flux {
        let surroundings = Surroundings {
            state: self.folder("state"),
            config: Ok(self.folder("config")),
            data: Ok(self.folder("data")),
            home: Some(self.folder("home")),
            variables: Vec::new(),
        };
        let program = self.folder(SHELL);
        let settled = Settled::read(surroundings, |_login| ShellToStart {
            program,
            login: false,
        });
        let opened_as = settled.window_config();
        let (window, record) = FakeWindow::new(opened_as.size);
        record.frame.set(Some(WindowFrame {
            size: opened_as.size,
            place: Some(opened_as.place.unwrap_or(SYSTEMS_PLACE)),
        }));
        let (renderer, drawn) = FakeRenderer::new();
        let (clock, moment) = FakeClock::new();
        let (sends, wakes) = channel();
        let wake = Wake::new(move || {
            // A run that has ended listens to nobody.
            let _unheard = sends.send(());
        });
        let parts = Parts {
            window,
            renderer,
            clock,
        };
        let engine = start_on(parts, wake, settled).unwrap_or_else(|error| panic!("{error}"));
        let mut flux = Flux {
            engine,
            opened_as,
            window: record,
            drawn,
            wakes,
            moment,
        };
        // The loop's first turn: the window's first frame, and what is
        // due before the first sleep.
        let _first = flux.frame();
        let _next_wake = flux.engine.before_sleep();
        flux
    }
}

// One run of Flux, from its start to its quit.
pub(crate) struct Flux {
    engine: Engine<FakeWindow, FakeRenderer, FakeClock>,
    // What the window was opened as: what a real start hands the system.
    pub(crate) opened_as: WindowConfig,
    window: Rc<WindowRecord>,
    drawn: Rc<RefCell<Vec<Asked>>>,
    wakes: Receiver<()>,
    // The moment its clock says, which stays until a story moves it on.
    moment: Rc<Cell<Instant>>,
}

impl Flux {
    // As the window's loop does until `done`: it sleeps until a thread
    // wakes it, and hands the wake on.
    pub(crate) fn until<D>(&mut self, what: &str, mut done: D)
    where
        D: FnMut(&mut Self) -> bool,
    {
        let deadline = Instant::now() + DEADLINE;
        while !done(self) {
            let left = deadline.saturating_duration_since(Instant::now());
            let woke = self.wakes.recv_timeout(left).is_ok();
            assert!(woke, "never: {what}. Flux shows {:?}", self.shown());
            self.engine.woken();
            let _next_wake = self.engine.before_sleep();
        }
    }

    // Every word of the frame Flux draws now, for a story that failed to
    // say what was on screen.
    pub(crate) fn shown(&mut self) -> Vec<String> {
        let frame = self.frame();
        frame.texts().map(|text| text.content.clone()).collect()
    }

    // The same, for what Flux takes from a settings file a person saved:
    // it looks at the file about once a second, so the clock is moved on
    // to each look. The watch starts from the file as its first look
    // finds it, on a thread of its own, at a moment no story can see. So
    // that text saved before that look is not taken for the file's first,
    // it is saved again before each look a line longer, which to the
    // watch is another file.
    pub(crate) fn until_it_reads<D>(&mut self, home: &Home, what: &str, mut done: D)
    where
        D: FnMut(&mut Self) -> bool,
    {
        let deadline = Instant::now() + DEADLINE;
        while !done(self) {
            assert!(Instant::now() < deadline, "never: {what}");
            home.save_settings(&format!("{}\n", home.settings_text()));
            self.later(TO_THE_NEXT_LOOK);
            if self.wakes.recv_timeout(A_LOOK).is_ok() {
                self.engine.woken();
                let _next_wake = self.engine.before_sleep();
            }
        }
    }

    // The clock moved on, and the loop woken as it asked to be.
    pub(crate) fn later(&mut self, by: Duration) {
        self.moment.set(self.moment.get() + by);
        let _next_wake = self.engine.before_sleep();
    }

    // A press of the left button at a place, and its release.
    pub(crate) fn click(&mut self, at: Point) {
        self.engine.input(Input::PointerMoved(at));
        for press in [Press::Pressed, Press::Released] {
            self.engine.input(Input::Button {
                button: Button::Left,
                press,
            });
        }
    }

    // The same on the first words drawn that read so.
    pub(crate) fn click_on(&mut self, words: &str) {
        let frame = self.frame();
        let Some(found) = frame.texts().find(|text| text.content == words) else {
            panic!(
                "nothing drawn says {words:?}. Flux shows {:?}",
                self.shown()
            );
        };
        self.click(Point::new(found.origin.x + 1.0, found.origin.y + 1.0));
    }

    // The key of an action, pressed and let go.
    pub(crate) fn press(&mut self, action: Action) {
        let chord = chord_of(action);
        self.engine.input(Input::Modifiers(chord.modifiers));
        self.engine.input(key_of(chord));
        self.engine.input(Input::Modifiers(Modifiers::default()));
    }

    // The window dragged to a place and a size, on a screen of one pixel
    // to a point.
    pub(crate) fn moved_to(&mut self, place: Point, size: (u32, u32)) {
        let (width, height) = size;
        let points = Size::new(
            f32::from(u16::try_from(width).unwrap_or(u16::MAX)),
            f32::from(u16::try_from(height).unwrap_or(u16::MAX)),
        );
        self.window.size.set(points);
        self.window.frame.set(Some(WindowFrame {
            size: points,
            place: Some(place),
        }));
        self.engine.resized(PixelSize { width, height });
    }

    // Where its window is and how large, as the system has it.
    pub(crate) fn frame_of_its_window(&self) -> (Size, Option<Point>) {
        let frame = self.window.frame.get();
        let frame = frame.unwrap_or_else(|| panic!("a window in full screen"));
        (frame.size, frame.place)
    }

    // The frame Flux draws now.
    pub(crate) fn frame(&mut self) -> DrawList {
        self.drawn.borrow_mut().clear();
        self.engine.draw();
        let asked = self.drawn.take();
        let frame = asked.into_iter().find_map(|asked| match asked {
            Asked::Draw { list, .. } => Some(list),
            Asked::Resize(_)
            | Asked::EndResize
            | Asked::SetScale(_)
            | Asked::SetTerminalFace(_)
            | Asked::SetInterfaceFamily(_)
            | Asked::SetInterfaceWeight(_) => None,
        });
        frame.unwrap_or_else(|| panic!("no frame was drawn"))
    }

    // Quit from the menu bar. It returns when Flux is gone, as a real
    // quit does: what it had to write is written.
    pub(crate) fn quit(mut self) {
        self.engine.pick(Action::Quit);
        assert!(self.engine.quitting());
    }
}

// Whether a frame says these words anywhere.
pub(crate) fn says(frame: &DrawList, words: &str) -> bool {
    frame.texts().any(|text| text.content == words)
}

// The same of words that are part of a longer line, as a notice's are.
pub(crate) fn says_of(frame: &DrawList, part: &str) -> bool {
    frame.texts().any(|text| text.content.contains(part))
}
