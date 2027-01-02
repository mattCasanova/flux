use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use flux_config::{Config, Footer, Sidebar};
use flux_drawlist::DrawList;
use flux_engine::{
    FaceNamed, Handed, MakeShell, News, PaneRules, Router, StateStart, TestCards, WindowShape,
};
use flux_font::{CellSize, Measure};
use flux_input::{Button, Input, Key, KeyInput, PointerShape, Press};
use flux_keys::{Action, Chord, KeySpec, Keymap};
use flux_math::{GridSize, Padding, PaneHeights, Point, Rect, Size, TerminalSize};
use flux_mux::{PaneId, Tab, TabId};
use flux_testscene::{
    CELL_PIXELS, HOME, HalfItsSize, KEYBOARD, STRIP_HEIGHT, TERMINAL_FONT, default_theme,
};
use flux_theme::Theme;
use flux_views::TerminalStyle;

use crate::fakes::{
    Board, Counts, Desk, DeskShells, Disk, Keeper, Lookups, NotingShells, ShellsRecord, Wanted,
};

// A test program cannot add methods to `Router`, another
// crate's type, so the ones the tests call on it are a trait of
// their own.
pub(crate) trait Drive {
    fn given(&mut self, input: Input) -> bool;
    fn drawn(&self) -> DrawList;
    fn act(&mut self, action: Action);
    fn shape(&self) -> PointerShape;
}

impl Drive for Router {
    fn given(&mut self, input: Input) -> bool {
        self.input(input, any_moment())
    }

    fn drawn(&self) -> DrawList {
        self.draw_list(any_moment())
    }

    fn act(&mut self, action: Action) {
        self.run(action, any_moment());
    }

    fn shape(&self) -> PointerShape {
        self.pointer_shape(any_moment())
    }
}

// Where a test does not turn on the time, any moment does.
pub(crate) fn any_moment() -> Handed<'static> {
    handed(Instant::now())
}

// On the made-up plain screen, whatever measures: a test of what a
// cell's pixels do hands its own (`pixels.rs`).
pub(crate) fn at_any_moment(text: &dyn Measure) -> Handed<'_> {
    Handed {
        text,
        pixels: &HalfItsSize,
        now: Instant::now(),
        date: DATE,
        zoom: 1.0,
    }
}

// The calendar's, whenever a test runs: the tests of the history
// (`history.rs`) hand their own.
pub(crate) const DATE: SystemTime = SystemTime::UNIX_EPOCH;

// What the engine hands the router at `now`, with the made-up measure.
pub(crate) const fn handed(now: Instant) -> Handed<'static> {
    Handed {
        text: &HalfItsSize,
        pixels: &HalfItsSize,
        now,
        date: DATE,
        zoom: 1.0,
    }
}

// How many lines a pane of these tests keeps of what has left its
// screen: more than any of them writes.
pub(crate) const LINES_KEPT: usize = 10_000;
// Under the made-up home.
pub(crate) const SETTINGS_FILE: &str = ".config/flux/config.toml";

// A Mac's: its three buttons cover the title bar's first 78 points.
pub(crate) const WINDOW: WindowShape = WindowShape {
    size: Size::new(1000.0, 600.0),
    buttons_width: 78.0,
};
pub(crate) const ON_THE_WINDOWS_BUTTONS: Point = Point::new(20.0, 17.0);
// The sidebar's, left of the foot's at the title bar's far end.
pub(crate) const ON_THE_BUTTON: Point = Point::new(938.0, 17.0);
pub(crate) const IN_THE_MAIN_AREA: Point = Point::new(600.0, 300.0);
pub(crate) const WASH: Rect = Rect::new(926.0, 5.0, 24.0, 24.0);

pub(crate) fn said(router: &Router) -> Vec<String> {
    router
        .drawn()
        .texts()
        .map(|text| text.content.clone())
        .collect()
}

pub(crate) fn flux() -> Router {
    with_sidebar(Config::default().sidebar)
}

pub(crate) fn with_sidebar(sidebar: Sidebar) -> Router {
    flux_with(WINDOW, Keymap::defaults(), sidebar)
}

// Every `Router` a test drives is made here, so what
// `Router::new` is handed is written once: a test says only
// what it changes.
pub(crate) fn flux_with(window: WindowShape, keymap: Keymap, sidebar: Sidebar) -> Router {
    Router::new(start(window, keymap, sidebar), any_moment())
}

// A test card in every pane, as in Flux itself until a shell runs.
pub(crate) fn start(window: WindowShape, keymap: Keymap, sidebar: Sidebar) -> StateStart {
    start_with(window, keymap, sidebar, Box::new(TestCards))
}

pub(crate) fn start_with(
    window: WindowShape,
    keymap: Keymap,
    sidebar: Sidebar,
    shells: Box<dyn MakeShell>,
) -> StateStart {
    StateStart {
        window,
        keymap,
        // The same on every machine: the tests of what a keyboard
        // changes (`keyboard.rs`) set their own.
        keyboard: KEYBOARD,
        home: Some(PathBuf::from(HOME)),
        theme: default_theme(),
        theme_named: None,
        sidebar,
        // None, so the panes' room is all of the main area: the
        // tests of the padding (`padding.rs`) set their own.
        padding: Padding::NONE,
        terminal: TerminalStyle::new(TERMINAL_FONT),
        face: FaceNamed::of(&Config::default()),
        scrollback_lines: LINES_KEPT,
        rules: PaneRules::of(&Config::default()),
        // None, so the panes' room is all of the main area: the tests
        // of the strip (`foot.rs`) turn it on.
        footer: Footer {
            show: false,
            muted: false,
        },
        keeps_tabs: true,
        // Where the settings page says they are saved: nothing is.
        settings_file: Some(Path::new(HOME).join(SETTINGS_FILE)),
        shells,
        // Nothing on it: the tests of a paste (`paste.rs`) put
        // their own there.
        clipboard: Board::empty().stand_in(),
        // Nobody answers: the tests of the branches (`branches.rs`)
        // put their own there.
        branches: Rc::<Lookups>::default().stand_in(),
        // Nor here: those of the strip (`foot.rs`) put their own there.
        changes: Rc::<Counts>::default().stand_in(),
        // Nor here: those of a Tab (`completion.rs`) put their own there.
        completions: Rc::<Wanted>::default().stand_in(),
        paths: Rc::<Disk>::default().stand_in(),
        // Nothing was run before: the tests of the history
        // (`history.rs`) put their own there.
        history: Rc::<Keeper>::default().stand_in(),
    }
}

// A router whose shells note what they are asked, with what they
// noted. `text` is the measure it is made with.
pub(crate) fn noting(
    window: WindowShape,
    sidebar: Sidebar,
    text: &dyn Measure,
) -> (Router, Rc<ShellsRecord>) {
    noting_with(window, sidebar, text, &Board::empty())
}

// The same, with what stands in for the clipboard.
pub(crate) fn noting_with(
    window: WindowShape,
    sidebar: Sidebar,
    text: &dyn Measure,
    board: &Rc<Board>,
) -> (Router, Rc<ShellsRecord>) {
    noting_around(
        window,
        sidebar,
        text,
        &Around {
            board: Rc::clone(board),
            ..Around::default()
        },
    )
}

// What stands in for the system round a state.
#[derive(Clone, Default)]
pub(crate) struct Around {
    pub(crate) board: Rc<Board>,
    pub(crate) keeper: Rc<Keeper>,
    pub(crate) wanted: Rc<Wanted>,
    pub(crate) looked_at: Rc<Disk>,
}

// The same, with all that stands in for the system.
pub(crate) fn noting_around(
    window: WindowShape,
    sidebar: Sidebar,
    text: &dyn Measure,
    around: &Around,
) -> (Router, Rc<ShellsRecord>) {
    let (shells, record) = NotingShells::new();
    let start = StateStart {
        clipboard: around.board.stand_in(),
        history: around.keeper.stand_in(),
        completions: around.wanted.stand_in(),
        paths: around.looked_at.stand_in(),
        ..start_with(window, Keymap::defaults(), sidebar, Box::new(shells))
    };
    (Router::new(start, at_any_moment(text)), record)
}

// The same, with `padding` kept clear round the panes.
pub(crate) fn noting_padded(
    window: WindowShape,
    sidebar: Sidebar,
    padding: Padding,
    text: &dyn Measure,
) -> (Router, Rc<ShellsRecord>) {
    let (shells, record) = NotingShells::new();
    let start = StateStart {
        padding,
        ..start_with(window, Keymap::defaults(), sidebar, Box::new(shells))
    };
    (Router::new(start, at_any_moment(text)), record)
}

// Cmd+B on a Mac, Ctrl+Shift+B on Linux: the chord the keymap shows.
pub(crate) fn chord_of(action: Action) -> Chord {
    Keymap::defaults()
        .chord_for(action)
        .unwrap_or_else(|| panic!("{action:?} has no chord"))
}

pub(crate) fn key_of(chord: Chord) -> Input {
    let key = match chord.key {
        KeySpec::Char(letter) => Key::Character(letter.to_string()),
        KeySpec::Named(named) => Key::Named(named),
    };
    Input::Key(KeyInput {
        logical: key.clone(),
        unmodified: key,
        text: None,
        press: Press::Pressed,
        repeat: false,
    })
}

pub(crate) fn press(router: &mut Router, chord: Chord) -> bool {
    assert!(
        !router.given(Input::Modifiers(chord.modifiers)),
        "a modifier alone draws nothing"
    );
    router.given(key_of(chord))
}

pub(crate) fn click(router: &mut Router, at: Point) -> bool {
    let _redrawn = router.given(Input::PointerMoved(at));
    router.given(Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    })
}

pub(crate) fn hidden() -> Router {
    with_sidebar(Sidebar {
        shown: false,
        ..Config::default().sidebar
    })
}

// The marks behind icon buttons, told from a tooltip's box by
// their color: the theme's for a lit icon button, thin.
pub(crate) fn washes(router: &Router) -> Vec<Rect> {
    let wash = router.theme().ui.icon_button.with_alpha(0.18);
    router
        .drawn()
        .rects()
        .filter(|&(_, color)| color == wash)
        .map(|(rect, _)| rect)
        .collect()
}

pub(crate) fn sidebar_drawn(router: &Router) -> Option<Rect> {
    router
        .drawn()
        .rects()
        .find(|&(_, color)| color == router.theme().ui.tab_bg)
        .map(|(rect, _)| rect)
}

pub(crate) const PLACEHOLDER: &str = "Search tabs...";
// Top to bottom, where the sidebar's head is: its search field's
// words are there, and no row's.
pub(crate) const HEAD: std::ops::Range<f32> = 34.0..68.0;

// Each row's top, in the sidebar's order, and whether it is the
// one marked as in front.
pub(crate) fn rows(router: &Router) -> Vec<(f32, bool)> {
    let ui = default_theme().ui;
    let marked: Vec<Rect> = router
        .drawn()
        .rects()
        .filter(|&(_, color)| color == ui.tab_focused_bg)
        .map(|(rect, _)| rect)
        .collect();
    // Beside the sidebar is the card of the row under the pointer.
    let across = sidebar_drawn(router).map_or(0.0, Rect::right);
    router
        .drawn()
        .texts()
        .filter(|text| !HEAD.contains(&text.origin.y) && text.origin.x < across)
        .map(|text| {
            let in_front = text.color == ui.tab_focused_text;
            let on_the_mark = marked
                .iter()
                .any(|row| row.origin.y < text.origin.y && text.origin.y < row.bottom());
            assert_eq!(in_front, on_the_mark, "the mark and the color agree");
            (text.origin.y, in_front)
        })
        .collect()
}

pub(crate) fn in_front(router: &Router) -> Vec<bool> {
    rows(router).into_iter().map(|(_, front)| front).collect()
}

// Every tab is called `~`, so only its id says which is which.
pub(crate) fn ids(router: &Router) -> Vec<TabId> {
    router.tabs().tabs().iter().map(Tab::id).collect()
}

pub(crate) fn with_tabs(count: usize) -> Router {
    let mut router = flux();
    for _ in 1..count {
        router.act(Action::NewTab);
    }
    router
}

pub(crate) const ON_THE_SEARCH: Point = Point::new(100.0, 51.0);
pub(crate) const ON_THE_PLUS: Point = Point::new(24.0, 51.0);
pub(crate) const ON_THE_FIRST_ROW: Point = Point::new(100.0, 80.0);

pub(crate) fn hovered(router: &Router) -> Vec<Rect> {
    let ui = default_theme().ui;
    let faint = ui.tab_bg.between(ui.tab_focused_bg);
    router
        .drawn()
        .rects()
        .filter(|&(_, color)| color == faint)
        .map(|(rect, _)| rect)
        .collect()
}

pub(crate) const LEFT_PRESS: Input = Input::Button {
    button: Button::Left,
    press: Press::Pressed,
};

pub(crate) const RIGHT_PRESS: Input = Input::Button {
    button: Button::Right,
    press: Press::Pressed,
};

pub(crate) const ON_THE_EDGE: Point = Point::new(231.0, 300.0);
pub(crate) const LEFT_RELEASE: Input = Input::Button {
    button: Button::Left,
    press: Press::Released,
};

// The sides of the line round the pane in focus: four while a
// tab has more than one pane, none while it has one.
pub(crate) fn outline_sides(router: &Router) -> Vec<Rect> {
    let accent = router.theme().ui.pane_accent;
    router
        .drawn()
        .rects()
        .filter(|&(_, color)| color == accent)
        .map(|(rect, _)| rect)
        .collect()
}

pub(crate) const IN_THE_RIGHT_PANE: Point = Point::new(800.0, 300.0);

pub(crate) fn in_full(router: &Router) -> bool {
    let sidebar = router.sidebar();
    (sidebar.room() - sidebar.width()).abs() < f32::EPSILON
}

// Where the panes lie in a window of `window`, worked out here and
// not asked of the router: below the title bar, 34 points high, and
// beside the sidebar while it shows, 48 wide as a rail, each as far
// as the window goes.
pub(crate) fn panes_room(router: &Router, window: Size) -> Rect {
    let sidebar = if !router.sidebar().shown() {
        0.0
    } else if in_full(router) {
        router.sidebar().width()
    } else {
        48.0
    }
    .min(window.width);
    let bar = window.height.min(34.0);
    Rect::new(sidebar, bar, window.width - sidebar, window.height - bar)
}

// The panes of the tab in front and where each lies, left to right
// and top to bottom.
pub(crate) fn places(router: &Router, window: Size) -> Vec<(PaneId, Rect)> {
    router
        .tabs()
        .current_tab()
        .map_or_default(|tab| tab.places(panes_room(router, window)))
}

// Every pane of every tab, in the tabs' order.
pub(crate) fn every_pane(router: &Router) -> Vec<PaneId> {
    router
        .tabs()
        .tabs()
        .iter()
        .flat_map(Tab::pane_ids)
        .collect()
}

// What a shell is told on the made-up plain screen: these cells,
// each the made-up cell's pixels, with no part of a row over.
pub(crate) const fn plain(grid: GridSize) -> TerminalSize {
    TerminalSize {
        grid,
        cell_pixels: CELL_PIXELS,
        heights: PaneHeights {
            strip: STRIP_HEIGHT,
            ..PaneHeights::NONE
        },
    }
}

// A size with no part of a row over, for a test that turns on none.
pub(crate) const fn in_whole_rows(size: TerminalSize) -> TerminalSize {
    TerminalSize {
        heights: PaneHeights {
            strip: size.heights.strip,
            ..PaneHeights::NONE
        },
        ..size
    }
}

pub(crate) const fn cells(columns: u16, rows: u16) -> TerminalSize {
    plain(GridSize { columns, rows })
}

// What a pane in `place` holds, worked out here and not asked of
// Flux: its whole cells, and never less than one each way.
pub(crate) fn holds(place: Rect, cell: CellSize) -> GridSize {
    let whole = cell.fit(place.size);
    GridSize {
        columns: whole.columns.max(1),
        rows: whole.rows.max(1),
    }
}

// A router whose one pane's first frame is taken, with nothing on it.
pub(crate) fn on_a_desk() -> (Router, Rc<Desk>) {
    on_a_desk_themed(default_theme())
}

// The same, with the theme the state is handed.
pub(crate) fn on_a_desk_themed(theme: Theme) -> (Router, Rc<Desk>) {
    on_a_desk_with(theme, &Board::empty())
}

// The same, with what stands in for the clipboard.
pub(crate) fn on_a_desk_with(theme: Theme, board: &Rc<Board>) -> (Router, Rc<Desk>) {
    let (shells, desk) = DeskShells::new();
    let sidebar = Config::default().sidebar;
    let start = StateStart {
        theme,
        clipboard: board.stand_in(),
        ..start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells))
    };
    let router = Router::new(start, any_moment());
    let _the_first = desk.takes();
    (router, desk)
}

// News of a pane's shell, as its wake tells it. True when what is
// drawn changed.
pub(crate) fn told(router: &mut Router, pane: PaneId) -> bool {
    router.hear(News::Shell(pane), any_moment())
}
