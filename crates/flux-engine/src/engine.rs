use std::mem;
use std::path::{Path, PathBuf};
use std::time::Instant;

use flux_clipboard::Clipboard;
use flux_config::Config;
use flux_input::{Input, PointerShape};
use flux_keys::{Action, Keyboard, Keymap};
use flux_lookup::{HistoryFiles, HistoryWorker};
use flux_math::{PixelSize, Point, Rect};
use flux_mux::PaneId;
use flux_renderer::Renderer;
use flux_window::{App, StartError, Waker, Window};

use crate::branch_worker::BranchWorker;
use crate::camera::Lens;
use crate::completion;
use crate::handed::Handed;
use crate::inbox::{Inbox, Messenger};
use crate::live::FaceNamed;
use crate::marked_shells::MarkedShells;
use crate::news::News;
use crate::own_writes;
use crate::parts::{self, Clock, EngineRenderer, EngineWindow, Parts, SystemClock};
use crate::paths;
use crate::router::{Router, StateStart, WindowShape};
use crate::saved::Saved;
use crate::settings;
use crate::settings_watch::SettingsWatch;
use crate::shell_sessions::{ShellSessions, ShellToStart};
use crate::terminal_font;
use crate::wake::Wake;

// The router's link to the window and the GPU: it hands inputs
// on and draws what the router says, and decides nothing
// itself. It meets both through traits (`parts.rs`), so it runs in a
// test with neither. It alone reads the clock, and hands the
// router the moment.
#[derive(Debug)]
pub struct Engine<W, R, C> {
    window: W,
    renderer: R,
    clock: C,
    router: Router,
    // What the window was last told, so it is told only of a change.
    pointer_shape: PointerShape,
    // The same of the caret's area: none until there is a caret.
    caret_area: Option<Rect>,
    // The same of the fonts and the zoom, which the renderer and the
    // engine's own camera have.
    face: FaceNamed,
    // Where the pointer is, in the window's points: it is another place
    // of Flux's at another zoom, which the router is then told.
    pointer: Option<Point>,
    saved: Saved,
    watch: SettingsWatch,
    inbox: Inbox,
}

// What `run` read before the window opened, for the engine to start
// on: `run` alone reads the environment. `folder` is the settings
// folder, if anything names one, and `home` the person's.
#[derive(Debug)]
pub(crate) struct Settled<'a> {
    pub(crate) config: &'a Config,
    pub(crate) keymap: Keymap,
    pub(crate) keyboard: Keyboard,
    pub(crate) folder: Option<&'a Path>,
    pub(crate) home: Option<PathBuf>,
    pub(crate) shell: ShellToStart,
    pub(crate) marks: Option<MarkedShells>,
    pub(crate) history: HistoryFiles,
}

// What the router is handed with each call, made here and nowhere
// else: the one renderer is both who measures and who says the cell
// in pixels, so the cell in points and the cell in pixels a keep
// reads are of one scale and one font. It measures through the
// camera's lens, so the layout and the zoom are one camera's.
fn handed<'a, R, C>(lens: &'a Lens<'_>, renderer: &'a R, clock: &C, now: Instant) -> Handed<'a>
where
    R: EngineRenderer,
    C: Clock,
{
    Handed {
        text: lens,
        pixels: renderer,
        now,
        date: clock.date(),
        zoom: lens.zoom(),
    }
}

fn history_worker(files: HistoryFiles, messenger: Messenger) -> HistoryWorker {
    HistoryWorker::start(files, move |found| messenger.tell(News::History(found)))
}

fn wake_of(messenger: &Messenger, pane: PaneId) -> Wake {
    let messenger = messenger.clone();
    Wake::new(move || messenger.tell(News::Shell(pane)))
}

impl Engine<Window, Renderer, SystemClock> {
    pub(crate) fn start(
        window: Window,
        waker: Waker,
        settled: Settled<'_>,
    ) -> Result<Self, StartError> {
        let Settled {
            config,
            keymap,
            keyboard,
            folder,
            home,
            shell,
            marks,
            history,
        } = settled;
        let renderer = parts::renderer(&window, config)?;
        let camera = FaceNamed::of(config).camera();
        // Whatever a thread has to tell the engine wakes the window's
        // loop, and the thread never knows there is a window. A
        // `Wake` is `Clone`: what starts a thread is handed one made
        // here. Each pane's shell is handed its own, which says
        // which pane it is.
        let (inbox, messenger) = Inbox::new(Wake::new(move || waker.wake()));
        let of_the_shells = messenger.clone();
        let shells = ShellSessions::new(shell, home.clone(), marks, move |pane| {
            wake_of(&of_the_shells, pane)
        });
        let clock = SystemClock;
        let router = Router::new(
            StateStart {
                window: WindowShape {
                    size: camera.size(window.size()),
                    buttons_width: window.buttons_width(),
                },
                keymap,
                keyboard,
                home,
                theme: settings::theme(&settings::themes(folder), config.theme.name.as_deref())?,
                theme_named: config.theme.name.clone(),
                sidebar: config.sidebar,
                padding: config.window.padding,
                terminal: terminal_font::style(config),
                face: FaceNamed::of(config),
                scrollback_lines: terminal_font::scrollback_lines(config),
                footer: config.footer,
                settings_file: folder.map(flux_config::file_in),
                shells: Box::new(shells),
                // Made and not yet opened: the system is asked for
                // its clipboard at the first paste.
                clipboard: Box::new(Clipboard::new()),
                branches: Box::new(BranchWorker::start(messenger.clone())),
                completions: Box::new(completion::worker(messenger.clone())),
                paths: Box::new(paths::worker(messenger.clone())),
                history: Box::new(history_worker(history, messenger.clone())),
            },
            handed(&camera.lens(&renderer), &renderer, &clock, clock.now()),
        );
        let saved = Saved::new(settings::file_to_save_in(folder, messenger.clone()), config);
        let parts = Parts {
            window,
            renderer,
            clock,
        };
        let mut engine = Self::new(parts, router, saved, inbox);
        engine.watch = folder.map_or_else(SettingsWatch::none, |folder| {
            SettingsWatch::start(folder, messenger)
        });
        Ok(engine)
    }
}

impl<W: EngineWindow, R: EngineRenderer, C: Clock> Engine<W, R, C> {
    // Asks for its first frame: nothing has been drawn yet.
    pub fn new(parts: Parts<W, R, C>, router: Router, saved: Saved, inbox: Inbox) -> Self {
        parts.window.request_redraw();
        Self {
            window: parts.window,
            renderer: parts.renderer,
            clock: parts.clock,
            pointer_shape: PointerShape::default(),
            caret_area: None,
            // The renderer was made with the font the router starts on.
            face: router.face().clone(),
            pointer: None,
            router,
            saved,
            watch: SettingsWatch::none(),
            inbox,
        }
    }

    // What other threads have told since the last look goes to the
    // router, all as of one moment. With nothing told, nothing
    // is asked of the router at all: this runs before every
    // sleep.
    fn take_news(&mut self) {
        let news = self.inbox.take();
        if news.is_empty() {
            return;
        }
        let now = self.clock.now();
        let lens = self.face.camera().lens(&self.renderer);
        let mut changed = false;
        for told in news {
            log::debug!("told of {}", told.kind());
            let Some(told) = own_writes::sift(&mut self.saved, &mut self.watch, told) else {
                continue;
            };
            changed |= self
                .router
                .hear(told, handed(&lens, &self.renderer, &self.clock, now));
        }
        self.settle(changed, now);
    }

    // The fonts are the renderer's and the zoom the camera's, and the
    // router says which the window is to have. What has not been put in
    // place is, and the router has the panes kept again, so each shell
    // learns its size in the new cell, or in the room there is at the new
    // zoom, before the frame is drawn. True when anything is drawn another
    // way.
    fn hand_on_the_font(&mut self, now: Instant) -> bool {
        let wanted = self.router.face();
        if *wanted == self.face {
            return false;
        }
        let had = mem::replace(&mut self.face, wanted.clone());
        let new_cell =
            had.asked() != self.face.asked() && self.renderer.set_terminal_face(self.face.asked());
        let family = &self.face.interface.font_family;
        let new_width =
            had.interface.font_family != *family && self.renderer.set_interface_family(family);
        let camera = self.face.camera();
        let zoomed = had.camera() != camera;
        if !(new_cell || new_width || zoomed) {
            return false;
        }
        let lens = camera.lens(&self.renderer);
        let handed = handed(&lens, &self.renderer, &self.clock, now);
        if !zoomed {
            let _kept = self.router.cell_changed(handed);
            return true;
        }
        // In one call, so the router never lays out with the zoom of one
        // moment in the room of another.
        self.router.resize(camera.size(self.window.size()), handed);
        if let Some(at) = self.pointer {
            let _drawn_anyway = self
                .router
                .input(camera.input(Input::PointerMoved(at)), handed);
        }
        true
    }

    // After the router has taken an input, a pick, news or a tick: the
    // renderer told the terminal's font if it changed, a frame if what
    // is drawn changed, the settings file told what is at rest, and the
    // window told the pointer's shape and the caret's area if either
    // changed.
    fn settle(&mut self, changed: bool, now: Instant) {
        let changed = self.hand_on_the_font(now) || changed;
        if changed {
            self.window.request_redraw();
        }
        for change in self.router.asked_to_save() {
            self.saved.keep(change);
        }
        if let Some(width) = self.router.sidebar_width_at_rest() {
            self.saved.keep_sidebar_width(width);
        }
        let camera = self.face.camera();
        let lens = camera.lens(&self.renderer);
        let handed = handed(&lens, &self.renderer, &self.clock, now);
        let shape = self.router.pointer_shape(handed);
        if shape != self.pointer_shape {
            self.window.set_pointer(shape);
            self.pointer_shape = shape;
        }
        // With no caret the window keeps the last: an input method
        // has nothing to compose into, and a caret that comes back
        // where it was need not be told again.
        let caret = self
            .router
            .caret_area(handed)
            .map(|area| camera.on_the_window(area));
        if let Some(area) = caret
            && caret != self.caret_area
        {
            self.window.set_caret_area(area);
            self.caret_area = caret;
        }
    }
}

impl<W: EngineWindow, R: EngineRenderer, C: Clock> App for Engine<W, R, C> {
    // Drawn before returning, not on a later redraw: while a window is
    // dragged to a new size, macOS stretches the last frame shown to
    // fit, and a frame of the old size wobbles. From here until the
    // next input the renderer shows each frame in step with the
    // window's size.
    fn resized(&mut self, size: PixelSize) {
        self.renderer.resize(size);
        let camera = self.face.camera();
        let lens = camera.lens(&self.renderer);
        let handed = handed(&lens, &self.renderer, &self.clock, self.clock.now());
        self.router.resize(camera.size(self.window.size()), handed);
        self.draw();
    }

    fn input(&mut self, input: Input) {
        if matches!(input, Input::PointerMoved(_)) {
            log::trace!("input: {input:?}");
        } else {
            log::debug!("input: {input:?}");
        }
        // winit does not say when a window stops being dragged to a
        // new size. While it is, macOS sends nothing but the sizes,
        // so the first input after one is the end of it; and a key is
        // an input, so no typed frame waits on the window's step.
        self.renderer.end_resize();
        if let Input::Scale(scale) = input {
            self.renderer.set_scale(scale);
        }
        match input {
            Input::PointerMoved(at) => self.pointer = Some(at),
            Input::PointerLeft => self.pointer = None,
            _ => {}
        }
        let now = self.clock.now();
        let camera = self.face.camera();
        let lens = camera.lens(&self.renderer);
        let changed = self.router.input(
            camera.input(input),
            handed(&lens, &self.renderer, &self.clock, now),
        );
        self.settle(changed, now);
    }

    // As an input is: it ends a resize, and the router is handed
    // the moment of it.
    fn pick(&mut self, action: Action) {
        log::debug!("picked in the menu bar: {action:?}");
        self.renderer.end_resize();
        let now = self.clock.now();
        let lens = self.face.camera().lens(&self.renderer);
        let changed = self
            .router
            .pick(action, handed(&lens, &self.renderer, &self.clock, now));
        self.settle(changed, now);
    }

    // Unlike an input, it does not end a resize: a wake is no doing
    // of the person's, and comes while the window is dragged to a
    // new size as at any other time.
    fn woken(&mut self) {
        self.take_news();
    }

    fn draw(&mut self) {
        let camera = self.face.camera();
        let lens = camera.lens(&self.renderer);
        let handed = handed(&lens, &self.renderer, &self.clock, self.clock.now());
        let list = self.router.draw_list(handed).zoomed(camera.zoom());
        self.renderer.draw(self.router.theme().background, &list);
    }

    // What the clock alone changed (a notice whose time is up, a rail
    // that has moved on) is drawn, and the window is told the next
    // moment it will change something. A rail may have slid to where
    // its search field's caret is, so that is told again too.
    fn before_sleep(&mut self) -> Option<Instant> {
        // Its own rule, whatever became of the wake: the engine does
        // not sleep on news it has not looked at.
        self.take_news();
        let now = self.clock.now();
        if self.router.tick(now) {
            self.settle(true, now);
        }
        let next_look = self.watch.look(now);
        let wakes = [self.router.next_wake(now), next_look];
        wakes.into_iter().flatten().min()
    }

    fn quitting(&self) -> bool {
        self.router.quitting()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use flux_lookup::HistoryFiles;
    use flux_mux::{Mux, PaneId, Tab};
    use flux_testdir::Scratch;

    use super::{history_worker, wake_of};
    use crate::inbox::Inbox;
    use crate::news::News;
    use crate::wake::Wake;

    // Only a thread that never comes waits this long.
    const NEVER_WOKEN: Duration = Duration::from_secs(20);

    // Two panes of one mux, as only a mux makes a pane's id.
    fn two_panes() -> (PaneId, PaneId) {
        let mut mux = Mux::new(None);
        let first = mux.current_tab().map(Tab::focus);
        mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        let second = mux.current_tab().map(Tab::focus);
        first
            .zip(second)
            .unwrap_or_else(|| panic!("a mux with no tab in front"))
    }

    #[test]
    fn a_shells_wake_puts_news_of_its_own_pane_in_the_inbox_and_wakes_the_loop() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&wakes);
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        let (first, second) = two_panes();
        let of_the_first = wake_of(&messenger, first);
        let of_the_second = wake_of(&messenger, second);
        assert!(inbox.take().is_empty(), "a wake made is no wake sent");

        of_the_second.wake();
        of_the_first.wake();
        of_the_second.wake();
        let panes: Vec<Option<PaneId>> = inbox
            .take()
            .iter()
            .map(|news| match news {
                News::Shell(pane) => Some(*pane),
                News::Saved(_)
                | News::NotSaved(_)
                | News::Branch(_)
                | News::History(_)
                | News::Completion(_)
                | News::Paths(_)
                | News::Settings(_)
                | News::Themes(_) => None,
            })
            .collect();
        assert_eq!(panes, [Some(second), Some(first), Some(second)]);
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            3,
            "the loop is woken for each"
        );
    }

    // The real thread, over a file made by hand.
    #[test]
    fn what_the_history_worker_reads_is_news_in_the_inbox_and_wakes_the_loop() {
        let data = Scratch::for_this_test(&[("history", ": 1:0;ls\n")]);
        let (woke, wakes) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _still_waiting = woke.send(());
        }));
        let files = HistoryFiles {
            folder: Some(data.path().to_path_buf()),
            shells: None,
        };
        let _worker = history_worker(files, messenger);
        assert_eq!(wakes.recv_timeout(NEVER_WOKEN), Ok(()));
        assert!(matches!(inbox.take()[..], [News::History(_)]));
    }
}
