use std::mem;
use std::time::Instant;

use flux_input::{Input, PointerShape};
use flux_keys::Action;
use flux_math::{PixelSize, Point, Rect};
use flux_window::App;

use crate::camera::Lens;
use crate::handed::Handed;
use crate::inbox::Inbox;
use crate::kept_tabs::{KeptTabs, TabsNews};
use crate::live::FaceNamed;
use crate::news::News;
use crate::parts::{Clock, EngineRenderer, EngineWindow, Parts};
use crate::router::Router;
use crate::saved::Saved;
use crate::settings_watch::SettingsWatch;
use crate::theme_files::{self, ThemeFiles};
use crate::{own_writes, terminal_font};

mod start;

pub use start::{Settled, start_on};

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
    // The same of its title: none where no tab has named it.
    title: Option<String>,
    // The same of the fonts and the zoom, which the renderer and the
    // engine's own camera have.
    face: FaceNamed,
    // Where the pointer is, in the window's points: it is another place
    // of Flux's at another zoom, which the router is then told.
    pointer: Option<Point>,
    saved: Saved,
    watch: SettingsWatch,
    // None where its thread did not start, and in a test that hands none.
    theme_files: Option<Box<dyn ThemeFiles>>,
    tabs: KeptTabs,
    inbox: Inbox,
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

impl<W: EngineWindow, R: EngineRenderer, C: Clock> Engine<W, R, C> {
    // Asks for its first frame: nothing has been drawn yet.
    pub fn new(parts: Parts<W, R, C>, router: Router, saved: Saved, inbox: Inbox) -> Self {
        parts.window.request_redraw();
        // It opened with the settings file's title, which no tab has yet
        // had a say in.
        let title = router.window_title();
        if let Some(named) = &title {
            parts.window.set_title(named);
        }
        Self {
            window: parts.window,
            renderer: parts.renderer,
            clock: parts.clock,
            pointer_shape: PointerShape::default(),
            caret_area: None,
            title,
            // The renderer was made with the font the router starts on.
            face: router.face().clone(),
            pointer: None,
            router,
            saved,
            watch: SettingsWatch::none(),
            theme_files: None,
            tabs: KeptTabs::none(),
            inbox,
        }
    }

    // Who writes a color set on the settings page in its theme's file.
    // With none, such a color is refused in words.
    pub fn write_themes_with(&mut self, files: Option<Box<dyn ThemeFiles>>) {
        self.theme_files = files;
    }

    // Who keeps the tabs for the next start. With none, as in a Flux
    // beside the one that holds the session, they are not kept.
    pub fn keep_tabs_with(&mut self, tabs: KeptTabs) {
        self.tabs = tabs;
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
        let another_family =
            had.interface.font_family != *family && self.renderer.set_interface_family(family);
        let weight = self.face.interface.font_weight;
        let another_weight = had.interface.font_weight != weight
            && self
                .renderer
                .set_interface_weight(terminal_font::words_weight(weight));
        let new_width = another_family || another_weight;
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

    fn hand_on_the_colors(&mut self, now: Instant) -> bool {
        let lens = self.face.camera().lens(&self.renderer);
        let handed = handed(&lens, &self.renderer, &self.clock, now);
        theme_files::hand_on(self.theme_files.as_deref(), &mut self.router, handed)
    }

    // After the router has taken an input, a pick, news or a tick: the
    // renderer told the terminal's font if it changed, a frame if what
    // is drawn changed, the settings file told what is at rest, the tabs
    // looked at for the next start, and the window told the pointer's
    // shape and the caret's area if either changed.
    fn settle(&mut self, changed: bool, now: Instant) {
        let changed = self.hand_on_the_colors(now) || changed;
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
        if self.router.quitting() {
            self.saved.keep_window(self.window.frame());
        }
        let router = &self.router;
        self.tabs.look(|| router.layout(), router.quitting(), now);
        let camera = self.face.camera();
        let lens = camera.lens(&self.renderer);
        let handed = handed(&lens, &self.renderer, &self.clock, now);
        if self.tabs.gave_up() {
            let _said = self.router.hear(News::Tabs(TabsNews::NotSaved), handed);
            self.window.request_redraw();
        }
        let shape = self.router.pointer_shape(handed);
        if shape != self.pointer_shape {
            self.window.set_pointer(shape);
            self.pointer_shape = shape;
        }
        // With no tab the window keeps its last name: it is closing.
        let title = self.router.window_title();
        if let Some(named) = &title
            && title != self.title
        {
            self.window.set_title(named);
            self.title = title;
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
        let router = &self.router;
        self.tabs.before(&input, || router.layout());
        if let Input::Scale(scale) = input {
            self.renderer.set_scale(scale);
        }
        match input {
            Input::PointerMoved(at) => self.pointer = Some(at),
            Input::PointerLeft => self.pointer = None,
            // The old Flux's: what is dragged comes from another program's
            // window, which is the one in front, and the path is typed
            // here.
            Input::Dropped(_) => self.window.come_forward(),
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
        let router = &self.router;
        self.tabs.before_a_pick(|| router.layout());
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
        if self.renderer.draw(self.router.theme().background, &list) {
            self.tabs.shown();
        }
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
        let router = &self.router;
        self.tabs.tick(|| router.layout(), now);
        let wakes = [router.next_wake(now), next_look, self.tabs.next_wake()];
        wakes.into_iter().flatten().min()
    }

    fn quitting(&self) -> bool {
        self.router.quitting()
    }
}
