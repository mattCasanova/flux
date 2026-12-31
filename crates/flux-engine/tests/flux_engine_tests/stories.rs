// Stories: Flux used as a person uses it, across more than one run,
// against real files. A start here is the one `run` makes
// (`Settled::read`, `start_on`): the settings folder is read, the
// threads are started, the files are written and watched. Only the
// window, the renderer and the clock are stand-ins, and the folders are
// made for the test, so nothing of the person's own is read.
//
// Each story waits for news up to a deadline: none sleeps for a while
// and hopes.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use flux_config::Config;
use flux_drawlist::DrawList;
use flux_engine::{Engine, Parts, Settled, ShellToStart, Surroundings, Wake, start_on};
use flux_input::{Input, Modifiers};
use flux_keys::Action;
use flux_math::{PixelSize, Point, Size};
use flux_testdir::Scratch;
use flux_window::{App as _, WindowConfig, WindowFrame};

use crate::drive::{chord_of, key_of};
use crate::fakes::{Asked, FakeClock, FakeRenderer, FakeWindow, WindowRecord};

mod window_as_left;

// Far longer than a thread takes to write a file: only word that never
// comes waits this long.
const DEADLINE: Duration = Duration::from_secs(20);
const SETTINGS: &str = "config/config.toml";
// Where the system puts a window that asks for no place.
const SYSTEMS_PLACE: Point = Point::new(120.0, 90.0);

// The folders of one person's Flux, which outlive each run of it.
pub(crate) struct Home {
    scratch: Scratch,
}

impl Home {
    // Of a person who has never started Flux: no settings file, and
    // nothing kept.
    pub(crate) fn new() -> Self {
        let scratch = Scratch::for_this_test(&[]);
        // The log, which `run` starts first, makes Flux's state folder.
        for made in ["state", "home"] {
            std::fs::create_dir_all(scratch.path().join(made))
                .unwrap_or_else(|error| panic!("{made}: {error}"));
        }
        Self { scratch }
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

    // Flux started, as `run` starts it, and its window opened as it asks.
    pub(crate) fn start(&self) -> Flux {
        let surroundings = Surroundings {
            state: self.folder("state"),
            config: Ok(self.folder("config")),
            data: Ok(self.folder("data")),
            home: Some(self.folder("home")),
            variables: Vec::new(),
        };
        // No story reads what a shell prints: where no PTY opens the pane
        // says so, and the story is the same.
        let settled = Settled::read(surroundings, |login| ShellToStart {
            program: PathBuf::from("/bin/sh"),
            login,
        });
        let opened_as = settled.window_config();
        let (window, record) = FakeWindow::new(opened_as.size);
        record.frame.set(Some(WindowFrame {
            size: opened_as.size,
            place: Some(opened_as.place.unwrap_or(SYSTEMS_PLACE)),
        }));
        let (renderer, drawn) = FakeRenderer::new();
        let (clock, _moment) = FakeClock::new();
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
        Flux {
            engine,
            opened_as,
            window: record,
            drawn,
            wakes,
        }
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
}

impl Flux {
    // As the window's loop does until `done`: it sleeps until a thread
    // wakes it, and hands the wake on.
    pub(crate) fn until<D>(&mut self, what: &str, done: D)
    where
        D: Fn() -> bool,
    {
        let deadline = Instant::now() + DEADLINE;
        while !done() {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(self.wakes.recv_timeout(left).is_ok(), "never: {what}");
            self.engine.woken();
            let _next_wake = self.engine.before_sleep();
        }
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
