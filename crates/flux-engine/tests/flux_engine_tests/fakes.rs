use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::io;
use std::mem;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Instant, SystemTime};

use flux_blocks::{CommandLine, End, Runs, Scrollback};
use flux_cells::Row;
use flux_clipboard::{ClipboardError, Held};
use flux_color::Color;
use flux_config::Change;
use flux_drawlist::DrawList;
use flux_engine::{
    BranchAsked, ChangesAsked, Clock, CompletionAsked, DetailAsked, EngineBranches, EngineChanges,
    EngineClipboard, EngineCompletions, EngineHistory, EnginePaths, EngineRenderer, EngineShell,
    EngineWindow, MakeShell, NoShell, PathsAsked, Sent, Settings, ShellStart, Signs, TestCards,
    ThemeFiles, ThemeJob,
};
use flux_font::{CellPixels, CellSize, Families, Font, Measure, TerminalFace, Weight};
use flux_history::Entry;
use flux_input::PointerShape;
use flux_marks::Nonce;
use flux_math::{PixelSize, Rect, RowsTall, RowsUp, Scale, Size, TerminalSize};
use flux_mux::PaneId;
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BoxRoom, BoxStands, BranchTold, ChangesTold, Facts,
    Headed, HiddenBytes, Latest, NoClear, PaneFrame, Picking, Replied, Reply, Selecting,
};
use flux_shell::LineKeys;
use flux_terminal::Terminal;
use flux_testscene::{CELL, CELL_PIXELS, HalfItsSize};
use flux_views::Dot;
use flux_window::WindowFrame;

use crate::drive::{DATE, in_whole_rows};

// The two keys every stand-in for a shell says it takes, and what the
// engine is then to send with each.
const KEYS: LineKeys = LineKeys::PLAIN;

pub(crate) fn submit_bytes(number: u32, line: &[u8], awaited: Option<u32>) -> Vec<u8> {
    KEYS.submit(number, line, awaited)
}

pub(crate) fn hand_back_bytes(number: u32, awaited: Option<u32>) -> Vec<u8> {
    KEYS.hand_back(number, awaited)
}

// Stand-ins for the tests: each does nothing but note what it was
// asked, in a record the test keeps a hold of after handing the
// stand-in over.

// A Mac's: what the system's three buttons cover of a window's top.
pub(crate) const BUTTONS_WIDTH: f32 = 78.0;

#[derive(Debug)]
pub(crate) struct WindowRecord {
    pub(crate) size: Cell<Size>,
    pub(crate) redraws_asked: Cell<usize>,
    pub(crate) pointers_shown: RefCell<Vec<PointerShape>>,
    pub(crate) titles: RefCell<Vec<String>>,
    pub(crate) came_forward: Cell<usize>,
    pub(crate) caret_areas: RefCell<Vec<Rect>>,
    // None, as in full screen, until a test sets one: a quit then saves
    // nothing of the window.
    pub(crate) frame: Cell<Option<WindowFrame>>,
}

#[derive(Debug)]
pub(crate) struct FakeWindow(Rc<WindowRecord>);

impl FakeWindow {
    pub(crate) fn new(size: Size) -> (Self, Rc<WindowRecord>) {
        let record = Rc::new(WindowRecord {
            size: Cell::new(size),
            redraws_asked: Cell::new(0),
            pointers_shown: RefCell::new(Vec::new()),
            titles: RefCell::new(Vec::new()),
            came_forward: Cell::new(0),
            caret_areas: RefCell::new(Vec::new()),
            frame: Cell::new(None),
        });
        (Self(Rc::clone(&record)), record)
    }
}

impl EngineWindow for FakeWindow {
    fn size(&self) -> Size {
        self.0.size.get()
    }

    fn request_redraw(&self) {
        self.0.redraws_asked.set(self.0.redraws_asked.get() + 1);
    }

    fn set_pointer(&self, shape: PointerShape) {
        self.0.pointers_shown.borrow_mut().push(shape);
    }

    fn set_title(&self, title: &str) {
        self.0.titles.borrow_mut().push(title.to_owned());
    }

    fn come_forward(&self) {
        self.0.came_forward.set(self.0.came_forward.get() + 1);
    }

    fn set_caret_area(&self, area: Rect) {
        self.0.caret_areas.borrow_mut().push(area);
    }

    fn frame(&self) -> Option<WindowFrame> {
        self.0.frame.get()
    }

    fn buttons_width(&self) -> f32 {
        BUTTONS_WIDTH
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Asked {
    Resize(PixelSize),
    EndResize,
    SetScale(Scale),
    // The family named.
    SetTerminalFace(String),
    SetInterfaceFamily(String),
    SetInterfaceWeight(Weight),
    Draw { background: Color, list: DrawList },
}

// Its cell is the made-up one until it is told a scale, as the real
// renderer's is another number of points, and of pixels, on another
// screen.
#[derive(Debug)]
pub(crate) struct FakeRenderer {
    asked: Rc<RefCell<Vec<Asked>>>,
    cell: CellSize,
    pixels: PixelSize,
    // The family last named and its line's height, as bits.
    face: Option<(String, u32)>,
    interface: String,
    words: Weight,
    // False while there is no frame to draw into, as at a launch on a
    // Mac: a draw is asked for and nothing is shown.
    frames: Rc<Cell<bool>>,
}

pub(crate) const WIDE_FAMILY: &str = "Wide";

fn is(scale: Scale, this: f32) -> bool {
    (scale.0 - this).abs() < f32::EPSILON
}

// The made-up cell at scales 1 and 3; at any other, a Retina
// screen's Menlo, which is half a point wider and a point taller.
pub(crate) fn cell_at(scale: Scale) -> CellSize {
    if is(scale, 1.0) || is(scale, 3.0) {
        CELL
    } else {
        CellSize {
            width: 8.5,
            height: 17.0,
        }
    }
}

// The same cells in pixels: the made-up cell's at scale 1, three
// times those at scale 3, where the cell is the same points, and a
// Retina screen's Menlo at any other. Made up, and not worked out
// from the points: the engine is to hand on what its renderer says.
pub(crate) fn pixels_at(scale: Scale) -> PixelSize {
    if is(scale, 1.0) {
        CELL_PIXELS
    } else if is(scale, 3.0) {
        PixelSize {
            width: 24,
            height: 48,
        }
    } else {
        PixelSize {
            width: 17,
            height: 34,
        }
    }
}

impl FakeRenderer {
    pub(crate) fn new() -> (Self, Rc<RefCell<Vec<Asked>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let renderer = Self {
            asked: Rc::clone(&asked),
            cell: CELL,
            pixels: CELL_PIXELS,
            face: None,
            interface: String::new(),
            words: Weight::Regular,
            frames: Rc::new(Cell::new(true)),
        };
        (renderer, asked)
    }

    pub(crate) fn frames(&self) -> Rc<Cell<bool>> {
        Rc::clone(&self.frames)
    }
}

impl Measure for FakeRenderer {
    fn width(&self, content: &str, font: Font) -> f32 {
        HalfItsSize.width(content, font)
    }

    fn cell(&self, _size: f32) -> CellSize {
        self.cell
    }
}

impl CellPixels for FakeRenderer {
    fn cell_pixels(&self, _size: f32) -> PixelSize {
        self.pixels
    }
}

impl EngineRenderer for FakeRenderer {
    fn resize(&mut self, size: PixelSize) {
        self.asked.borrow_mut().push(Asked::Resize(size));
    }

    fn end_resize(&mut self) {
        self.asked.borrow_mut().push(Asked::EndResize);
    }

    fn set_scale(&mut self, scale: Scale) {
        self.cell = cell_at(scale);
        self.pixels = pixels_at(scale);
        self.asked.borrow_mut().push(Asked::SetScale(scale));
    }

    // Another font than the last named is a change, as the renderer's own.
    // One family has another cell: a Retina screen's.
    fn set_terminal_face(&mut self, terminal: TerminalFace<'_>) -> bool {
        let named = (terminal.family.to_owned(), terminal.line_spacing.to_bits());
        let changed = self.face.as_ref() != Some(&named);
        self.face = Some(named);
        if terminal.family == WIDE_FAMILY {
            self.cell = cell_at(Scale(2.0));
            self.pixels = pixels_at(Scale(2.0));
        }
        self.asked
            .borrow_mut()
            .push(Asked::SetTerminalFace(terminal.family.to_owned()));
        changed
    }

    // Another family than the last named is a change. None was named at
    // the start: the system's own.
    fn set_interface_family(&mut self, family: &str) -> bool {
        let changed = self.interface != family;
        family.clone_into(&mut self.interface);
        self.asked
            .borrow_mut()
            .push(Asked::SetInterfaceFamily(family.to_owned()));
        changed
    }

    // Regular at the start, as the settings are with none said.
    fn set_interface_weight(&mut self, weight: Weight) -> bool {
        let changed = self.words != weight;
        self.words = weight;
        self.asked
            .borrow_mut()
            .push(Asked::SetInterfaceWeight(weight));
        changed
    }

    fn draw(&mut self, background: Color, list: &DrawList) -> bool {
        self.asked.borrow_mut().push(Asked::Draw {
            background,
            list: list.clone(),
        });
        self.frames.get()
    }

    fn families(&self) -> Families {
        Families::default()
    }
}

// Says the moment the test last set, and stays there until it sets
// another.
#[derive(Debug)]
pub(crate) struct FakeClock(Rc<Cell<Instant>>);

impl FakeClock {
    pub(crate) fn new() -> (Self, Rc<Cell<Instant>>) {
        let moment = Rc::new(Cell::new(Instant::now()));
        (Self(Rc::clone(&moment)), moment)
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.0.get()
    }

    fn date(&self) -> SystemTime {
        DATE
    }
}

// Notes each change it is asked to save, and saves none: no word of a
// write comes but what a test tells the engine.
#[derive(Debug)]
pub(crate) struct FakeSettings(Rc<RefCell<Vec<Change>>>);

impl FakeSettings {
    pub(crate) fn new() -> (Self, Rc<RefCell<Vec<Change>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        (Self(Rc::clone(&asked)), asked)
    }
}

impl Settings for FakeSettings {
    fn save(&self, changes: Vec<Change>) -> bool {
        self.0.borrow_mut().extend(changes);
        true
    }
}

// Notes each thing asked of the themes folder, and does none: no word of
// a color comes but what a test tells the engine.
#[derive(Debug)]
pub(crate) struct FakeThemes(Rc<RefCell<Vec<ThemeJob>>>);

impl FakeThemes {
    pub(crate) fn new() -> (Self, Rc<RefCell<Vec<ThemeJob>>>) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        (Self(Rc::clone(&asked)), asked)
    }
}

impl ThemeFiles for FakeThemes {
    fn ask(&self, job: ThemeJob) -> bool {
        self.0.borrow_mut().push(job);
        true
    }
}

// The sidebar's width, saved at each of these in turn.
pub(crate) fn widths(each: &[f32]) -> Vec<Change> {
    each.iter()
        .map(|width| flux_config::rows::SIDEBAR_WIDTH.set_to(*width))
        .collect()
}

// What a new shell was handed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Made {
    pub(crate) pane: PaneId,
    pub(crate) folder: Option<PathBuf>,
    pub(crate) size: TerminalSize,
}

// What the shells of a `NotingShells` were asked, in the order asked,
// and whether a shell asked for now can be started at all.
#[derive(Debug, Default)]
pub(crate) struct ShellsRecord {
    made: RefCell<Vec<Made>>,
    refused: RefCell<Vec<PaneId>>,
    resized: RefCell<Vec<(PaneId, TerminalSize)>>,
    shown: RefCell<Vec<(PaneId, bool)>>,
    sent: RefCell<Vec<(PaneId, Vec<u8>)>>,
    scrolled: RefCell<Vec<(PaneId, RowsUp)>>,
    rested: RefCell<Vec<PaneId>>,
    dropped: RefCell<Vec<PaneId>>,
    sizes: RefCell<HashMap<PaneId, TerminalSize>>,
    hidden: RefCell<HashSet<PaneId>>,
    failing: Cell<Option<&'static str>>,
    ended: RefCell<HashSet<PaneId>>,
    said_ended: RefCell<HashSet<PaneId>>,
    ending_at_once: Cell<bool>,
    folders: RefCell<HashMap<PaneId, &'static str>>,
    said_folders: RefCell<HashMap<PaneId, &'static str>>,
    // Only a store of blocks makes the name of one.
    commands: RefCell<HashMap<PaneId, Scrollback>>,
    said_commands: RefCell<HashMap<PaneId, SaidCommands>>,
    // Of each command started, the line, until a take gives it; and all that
    // takes gave, in the order they did.
    started: RefCell<Vec<(PaneId, String)>>,
    said_started: RefCell<Vec<String>>,
    // Every other shell made from now on has a box over its prompt.
    giving_boxes: Cell<bool>,
    boxes: RefCell<HashMap<PaneId, SaidBox>>,
}

// A shell with a box, as its marks would have it said: a prompt that is open
// while no command runs, a reply to all that Flux sends by its two private
// keys, and another prompt after each line taken.
#[derive(Debug)]
struct SaidBox {
    prompts: Scrollback,
    opened: usize,
    // Whether its prompt was open at the last take.
    is_open: bool,
    replies: Vec<Reply>,
    last_taken: Option<u32>,
    ran: bool,
    card: Option<PaneFrame>,
}

impl SaidBox {
    fn new() -> Self {
        let mut said = Self {
            prompts: Scrollback::new(9),
            opened: 1,
            is_open: false,
            replies: Vec::new(),
            last_taken: None,
            ran: false,
            card: None,
        };
        said.prompts.start_prompt(0, None);
        said
    }

    fn another_prompt(&mut self) {
        self.opened += 1;
        self.prompts.keep(&[Row::default()]);
        self.prompts.start_prompt(0, None);
    }

    fn room(&self, size: TerminalSize) -> Option<BoxRoom> {
        let one_row = size.heights.input_box;
        let above = size.grid.room(size.heights.over).less(one_row);
        (above >= RowsTall::ROW).then(|| BoxRoom {
            stands: BoxStands::Open,
            tall: one_row.and(size.heights.box_grows),
            heads: Some(Headed {
                prompt: self.prompts.newest_prompt().expect("it has one"),
                command: None,
            }),
        })
    }

    // The frame is another where the box came or went.
    fn latest(&mut self, card: Latest, runs: bool, size: TerminalSize) -> Latest {
        let replies = mem::take(&mut self.replies);
        let was_taken = replies.iter().any(|reply| reply.said == Replied::Taken);
        if mem::replace(&mut self.ran, runs || was_taken) && !runs && !was_taken {
            self.another_prompt();
        }
        let room = self.room(size).filter(|_| !runs && !was_taken);
        let changed = mem::replace(&mut self.is_open, room.is_some()) != room.is_some();
        let is_new = card.frame.is_some() || changed;
        if card.frame.is_some() {
            self.card = card.frame;
        }
        let frame = self.card.clone().filter(|_| is_new);
        Latest {
            frame: frame.map(|frame| match &room {
                Some(room) => frame
                    .with_over(size.heights.over)
                    .with_input_box(room.clone()),
                None => frame,
            }),
            facts: Facts {
                prompt: self.prompts.newest_prompt(),
                box_is_open: room.is_some(),
                prompts_opened: self.opened,
                ..card.facts
            },
            replies,
            ..card
        }
    }

    // Each thing sent by a private key is its number, up to the first `;`.
    fn is_sent(&mut self, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        for (key, said) in [
            (ASK_KEY, Replied::Line(Vec::new().into())),
            (SUBMIT_KEY, Replied::Taken),
        ] {
            if let Some((_, after)) = text.split_once(key) {
                let number = after.split(';').next().and_then(|to| to.parse().ok());
                let to = Some(number.expect("a number"));
                if said == Replied::Taken {
                    self.last_taken = to;
                }
                let last = self.last_taken;
                self.replies.push(Reply { to, last, said });
            }
        }
    }
}

const SUBMIT_KEY: &str = "\x1b[=133;1~";
const ASK_KEY: &str = "\x1b[=133;2~";

// What only Flux sends a shell, and no key a person pressed.
pub(crate) fn is_a_submit(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes).contains(SUBMIT_KEY)
}

pub(crate) fn is_an_ask(bytes: &[u8]) -> bool {
    bytes.starts_with(ASK_KEY.as_bytes()) && !is_a_submit(bytes)
}

// What a shell has said of its commands, and the worst of what ended that
// it said while its pane was not on screen: the least a row must say of it.
#[derive(Clone, Debug, Default)]
struct SaidCommands {
    runs: Option<Runs>,
    // The code of each that ended since the last take, however many.
    codes_to_say: Vec<i32>,
    unseen: Option<Dot>,
}

// What stands in for the system's clipboard, which no test reads:
// it holds what the test put on it, or cannot be read for the
// reason the test gave, and counts its reads.
#[derive(Debug)]
pub(crate) struct Board {
    held: RefCell<Result<Held, &'static str>>,
    reads: Cell<usize>,
}

impl Board {
    pub(crate) fn holding(held: Held) -> Rc<Self> {
        Rc::new(Self {
            held: RefCell::new(Ok(held)),
            reads: Cell::new(0),
        })
    }

    pub(crate) fn empty() -> Rc<Self> {
        Self::holding(Held::Nothing)
    }

    pub(crate) fn hold(&self, held: Held) {
        *self.held.borrow_mut() = Ok(held);
    }

    // From now on it cannot be opened, for the reason given.
    pub(crate) fn fail(&self, why: &'static str) {
        *self.held.borrow_mut() = Err(why);
    }

    // The text on it, where it is text.
    pub(crate) fn text(&self) -> Option<String> {
        match &*self.held.borrow() {
            Ok(Held::Text(text)) => Some(text.clone()),
            Ok(Held::Files(_) | Held::Picture | Held::Nothing) | Err(_) => None,
        }
    }

    pub(crate) fn reads(&self) -> usize {
        self.reads.get()
    }

    // What a state is handed as its clipboard.
    pub(crate) fn stand_in(self: &Rc<Self>) -> Box<dyn EngineClipboard> {
        Box::new(OnTheBoard(Rc::clone(self)))
    }
}

impl Default for Board {
    fn default() -> Self {
        Self {
            held: RefCell::new(Ok(Held::Nothing)),
            reads: Cell::new(0),
        }
    }
}

#[derive(Debug)]
struct OnTheBoard(Rc<Board>);

impl EngineClipboard for OnTheBoard {
    fn read(&mut self) -> Result<Held, ClipboardError> {
        self.0.reads.set(self.0.reads.get() + 1);
        match &*self.0.held.borrow() {
            Ok(held) => Ok(held.clone()),
            Err(why) => Err(ClipboardError::NotOpened(Box::new(io::Error::other(*why)))),
        }
    }

    fn write(&mut self, text: String) -> Result<(), ClipboardError> {
        let mut held = self.0.held.borrow_mut();
        if let Err(why) = &*held {
            return Err(ClipboardError::Refused(Box::new(io::Error::other(*why))));
        }
        *held = Ok(Held::Text(text));
        drop(held);
        Ok(())
    }
}

// What stands in for whoever looks branches up: it notes what it is
// asked, and the test answers, when it likes or never.
#[derive(Debug, Default)]
pub(crate) struct Lookups(RefCell<Vec<BranchAsked>>);

impl Lookups {
    // What it was asked since the last look, in the order asked.
    pub(crate) fn asked(&self) -> Vec<BranchAsked> {
        self.0.take()
    }

    // What a state is handed as who looks them up.
    pub(crate) fn stand_in(self: &Rc<Self>) -> Box<dyn EngineBranches> {
        Box::new(AskedOf(Rc::clone(self)))
    }
}

#[derive(Debug)]
struct AskedOf(Rc<Lookups>);

impl EngineBranches for AskedOf {
    fn ask(&mut self, asked: BranchAsked) {
        self.0.0.borrow_mut().push(asked);
    }
}

// The same for whoever asks git what is changed.
#[derive(Debug, Default)]
pub(crate) struct Counts(RefCell<Vec<ChangesAsked>>);

impl Counts {
    pub(crate) fn asked(&self) -> Vec<ChangesAsked> {
        self.0.take()
    }

    pub(crate) fn stand_in(self: &Rc<Self>) -> Box<dyn EngineChanges> {
        Box::new(CountsOf(Rc::clone(self)))
    }
}

#[derive(Debug)]
struct CountsOf(Rc<Counts>);

impl EngineChanges for CountsOf {
    fn ask(&mut self, asked: ChangesAsked) {
        self.0.0.borrow_mut().push(asked);
    }
}

// The same for whoever looks up what a word may be completed to.
#[derive(Debug, Default)]
pub(crate) struct Wanted(RefCell<Vec<CompletionAsked>>);

impl Wanted {
    pub(crate) fn asked(&self) -> Vec<CompletionAsked> {
        self.0.take()
    }

    pub(crate) fn stand_in(self: &Rc<Self>) -> Box<dyn EngineCompletions> {
        Box::new(WantedOf(Rc::clone(self)))
    }
}

#[derive(Debug)]
struct WantedOf(Rc<Wanted>);

impl EngineCompletions for WantedOf {
    fn look_up(&mut self, asked: CompletionAsked, _now: Instant) {
        self.0.0.borrow_mut().push(asked);
    }
}

// What stands in for who looks at the disk for the colors of a line: the same.
#[derive(Debug, Default)]
pub(crate) struct Disk {
    asked: RefCell<Vec<PathsAsked>>,
    closely: RefCell<Vec<DetailAsked>>,
}

impl Disk {
    pub(crate) fn asked(&self) -> Vec<PathsAsked> {
        self.asked.take()
    }

    // What was asked for the card beside a menu's row.
    pub(crate) fn asked_closely(&self) -> Vec<DetailAsked> {
        self.closely.take()
    }

    pub(crate) fn stand_in(self: &Rc<Self>) -> Box<dyn EnginePaths> {
        Box::new(DiskOf(Rc::clone(self)))
    }
}

#[derive(Debug)]
struct DiskOf(Rc<Disk>);

impl EnginePaths for DiskOf {
    fn look_at(&mut self, asked: PathsAsked, _now: Instant) {
        self.0.asked.borrow_mut().push(asked);
    }

    fn look_closely(&mut self, asked: DetailAsked, _now: Instant) {
        self.0.closely.borrow_mut().push(asked);
    }
}

// What stands in for who has the history on the disk: it notes what it is
// told to keep, and how often it is asked to read again.
#[derive(Debug, Default)]
pub(crate) struct Keeper {
    kept: RefCell<Vec<Entry>>,
    reads: Cell<usize>,
}

impl Keeper {
    // Since the last look, in the order it was told.
    pub(crate) fn kept(&self) -> Vec<(String, Option<u64>)> {
        let kept = self.kept.take();
        kept.iter()
            .map(|entry| (entry.command().to_owned(), entry.at()))
            .collect()
    }

    pub(crate) fn reads(&self) -> usize {
        self.reads.take()
    }

    pub(crate) fn stand_in(self: &Rc<Self>) -> Box<dyn EngineHistory> {
        Box::new(KeptBy(Rc::clone(self)))
    }
}

#[derive(Debug)]
struct KeptBy(Rc<Keeper>);

impl EngineHistory for KeptBy {
    fn keep(&mut self, entry: Entry) {
        self.0.kept.borrow_mut().push(entry);
    }

    fn read_again(&mut self) {
        self.0.reads.set(self.0.reads.get() + 1);
    }
}

impl ShellsRecord {
    pub(crate) fn made(&self) -> Vec<Made> {
        self.made.borrow().clone()
    }

    pub(crate) fn dropped(&self) -> Vec<PaneId> {
        self.dropped.borrow().clone()
    }

    // From now on no shell starts, for the reason given, until
    // `start_again`: what the system says when no PTY is left.
    pub(crate) fn fail(&self, why: &'static str) {
        self.failing.set(Some(why));
    }

    pub(crate) fn start_again(&self) {
        self.failing.set(None);
    }

    // A pane's shell ends, as its program leaving does: it says so
    // at every take from now on, and tells nobody. The news of it,
    // which a real shell's wake brings, is the test's to hand in.
    pub(crate) fn end(&self, pane: PaneId) {
        self.ended.borrow_mut().insert(pane);
    }

    // Whether each shell made from now on has ended before its
    // first take, as a shell does whose start-up file says `exit`.
    pub(crate) fn end_at_once(&self, at_once: bool) {
        self.ending_at_once.set(at_once);
    }

    pub(crate) fn has_ended(&self, pane: PaneId) -> bool {
        self.ended.borrow().contains(&pane)
    }

    // Whether a pane's shell has said, at a take, that it has ended:
    // from then on whoever took knows.
    pub(crate) fn said_ended(&self, pane: PaneId) -> bool {
        self.said_ended.borrow().contains(&pane)
    }

    // A pane's shell goes to a folder, as `cd` does: it says so at every
    // take from now on, and tells nobody.
    pub(crate) fn go(&self, pane: PaneId, folder: &'static str) {
        self.folders.borrow_mut().insert(pane, folder);
    }

    // The folder a pane's shell said at the last take, if it said one.
    pub(crate) fn said_folder(&self, pane: PaneId) -> Option<&'static str> {
        self.said_folders.borrow().get(&pane).copied()
    }

    // A pane's shell starts a command, or the one that runs there ends, as
    // its marks say: at every take from now on, and it tells nobody.
    pub(crate) fn start_command(&self, pane: PaneId, line: &str) {
        self.started.borrow_mut().push((pane, line.to_owned()));
        let line = CommandLine::Said(line.as_bytes().to_vec().into());
        let mut commands = self.commands.borrow_mut();
        let kept = commands.entry(pane).or_insert_with(|| Scrollback::new(1));
        kept.start(&[], line, None);
    }

    // What takes gave since the last look.
    pub(crate) fn said_started(&self) -> Vec<String> {
        self.said_started.take()
    }

    fn say_started(&self, pane: PaneId) -> Vec<HiddenBytes> {
        let mut started = self.started.borrow_mut();
        let of_the_pane = started.extract_if(.., |(of, _)| *of == pane);
        let lines: Vec<String> = of_the_pane.map(|(_, line)| line).collect();
        self.said_started.borrow_mut().extend(lines.iter().cloned());
        lines
            .into_iter()
            .map(|line| line.into_bytes().into())
            .collect()
    }

    pub(crate) fn end_command(&self, pane: PaneId, exit_code: i32) {
        if let Some(kept) = self.commands.borrow_mut().get_mut(&pane) {
            let ran_for = None;
            kept.end(&[], End::Known { exit_code, ran_for });
            let mut said = self.said_commands.borrow_mut();
            said.entry(pane).or_default().codes_to_say.push(exit_code);
        }
    }

    pub(crate) fn runs_a_command(&self, pane: PaneId) -> bool {
        let commands = self.commands.borrow();
        commands.get(&pane).and_then(Scrollback::running).is_some()
    }

    // The command a pane's shell last said it runs, and the dot that and
    // what ended off screen since come to.
    pub(crate) fn said_of_commands(&self, pane: PaneId) -> (Option<String>, Option<Dot>) {
        let said = self.said_commands.borrow();
        let Some(SaidCommands { runs, unseen, .. }) = said.get(&pane) else {
            return (None, None);
        };
        let line = runs.as_ref().map(|runs| match &runs.line {
            CommandLine::Said(line) => String::from_utf8_lossy(line.as_bytes()).into_owned(),
            other => panic!("{other:?} in a walk"),
        });
        let dot = match (unseen, runs) {
            (Some(Dot::Failed), _) => Some(Dot::Failed),
            (_, Some(_)) => Some(Dot::Running),
            (unseen, None) => *unseen,
        };
        (line, dot)
    }

    fn say_commands(&self, pane: PaneId) -> Facts {
        let commands = self.commands.borrow();
        let Some(kept) = commands.get(&pane) else {
            return Facts::NONE;
        };
        let facts = Facts {
            running: kept.running(),
            last_ended: kept.last_ended(),
            last_failed: kept.last_failed(),
            ..Facts::NONE
        };
        let mut said = self.said_commands.borrow_mut();
        let said = said.entry(pane).or_default();
        for code in said.codes_to_say.drain(..) {
            if self.is_shown(pane) {
                continue;
            }
            said.unseen = match code {
                0_i32 => said.unseen.or(Some(Dot::Finished)),
                _ => Some(Dot::Failed),
            };
        }
        said.runs.clone_from(&facts.running);
        facts
    }

    pub(crate) fn give_boxes(&self) {
        self.giving_boxes.set(true);
    }

    // Whether a pane's box had its prompt open at the last take, and has
    // been sent no line since.
    pub(crate) fn has_a_box_with_the_keys(&self, pane: PaneId) -> bool {
        let boxes = self.boxes.borrow();
        boxes.get(&pane).is_some_and(|said| {
            let mut replies = said.replies.iter();
            said.is_open && replies.all(|reply| reply.said != Replied::Taken)
        })
    }

    // Whether it would say so at a take now, which is what a paste goes by.
    pub(crate) fn would_have_the_keys(&self, pane: PaneId) -> bool {
        let boxes = self.boxes.borrow();
        let size = self.sizes.borrow().get(&pane).copied();
        let (Some(said), Some(size)) = (boxes.get(&pane), size) else {
            return false;
        };
        let mut replies = said.replies.iter();
        let is_taken = replies.any(|reply| reply.said == Replied::Taken);
        // A line of several rows that is taken leaves a lower box, whose frame
        // is another take: by that one the next prompt is there.
        let is_taken_again = !size.heights.box_grows.is_none();
        !self.runs_a_command(pane) && (!is_taken || is_taken_again) && said.room(size).is_some()
    }

    // Whether the last frame it gave has room for one.
    pub(crate) fn shows_a_box(&self, pane: PaneId) -> bool {
        let boxes = self.boxes.borrow();
        boxes.get(&pane).is_some_and(|said| said.is_open)
    }

    // How many shells have said so.
    pub(crate) fn ends_said(&self) -> usize {
        self.said_ended.borrow().len()
    }

    // The panes a shell was asked for and could not be started.
    pub(crate) fn refused(&self) -> Vec<PaneId> {
        self.refused.borrow().clone()
    }

    // Each new size a shell was told since the last look, in whole
    // rows. The size a shell is made with is not among them: that is
    // in `made`.
    pub(crate) fn told(&self) -> Vec<(PaneId, TerminalSize)> {
        let told = self.resized.take().into_iter();
        told.map(|(pane, size)| (pane, in_whole_rows(size)))
            .collect()
    }

    // Each shell told whether its pane is on screen, since the last
    // look. A shell is shown from its making, and is told nothing
    // then.
    pub(crate) fn shown(&self) -> Vec<(PaneId, bool)> {
        self.shown.take()
    }

    // What each shell was sent since the last look, in the order
    // sent: the bytes of one key, or of one text composed, each.
    pub(crate) fn sent(&self) -> Vec<(PaneId, Vec<u8>)> {
        self.sent.take()
    }

    // How far each shell's view was told to go since the last
    // look, in the order told.
    pub(crate) fn scrolled(&self) -> Vec<(PaneId, RowsUp)> {
        self.scrolled.take()
    }

    // Each shell whose view was told to rest since the last look.
    pub(crate) fn rested(&self) -> Vec<PaneId> {
        self.rested.take()
    }

    // What a pane's shell was last told of being on screen. It is
    // shown from its making.
    pub(crate) fn is_shown(&self, pane: PaneId) -> bool {
        !self.hidden.borrow().contains(&pane)
    }

    // The size a pane's shell has, in whole rows: the last it was told,
    // at its making or since.
    pub(crate) fn size_of(&self, pane: PaneId) -> Option<TerminalSize> {
        self.told_last(pane).map(in_whole_rows)
    }

    // The same as it was told, with any part of a row.
    pub(crate) fn told_last(&self, pane: PaneId) -> Option<TerminalSize> {
        self.sizes.borrow().get(&pane).copied()
    }

    // The panes with a shell: each made and not since dropped.
    pub(crate) fn alive(&self) -> Vec<PaneId> {
        let dropped = self.dropped.borrow();
        self.made
            .borrow()
            .iter()
            .map(|made| made.pane)
            .filter(|pane| !dropped.contains(pane))
            .collect()
    }
}

// Makes test cards, each inside a shell that notes what it is asked.
// Told to fail, it starts none and says why.
#[derive(Debug)]
pub(crate) struct NotingShells(Rc<ShellsRecord>);

impl NotingShells {
    pub(crate) fn new() -> (Self, Rc<ShellsRecord>) {
        let record = Rc::new(ShellsRecord::default());
        (Self(Rc::clone(&record)), record)
    }
}

impl MakeShell for NotingShells {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        if let Some(why) = self.0.failing.get() {
            self.0.refused.borrow_mut().push(start.pane);
            return Err(NoShell::new(io::Error::other(why)));
        }
        self.0.made.borrow_mut().push(Made {
            pane: start.pane,
            folder: start.folder.map(PathBuf::from),
            size: in_whole_rows(start.size),
        });
        self.0.sizes.borrow_mut().insert(start.pane, start.size);
        let is_even = self.0.made.borrow().len().is_multiple_of(2);
        if self.0.giving_boxes.get() && is_even {
            let mut boxes = self.0.boxes.borrow_mut();
            boxes.insert(start.pane, SaidBox::new());
        }
        if self.0.ending_at_once.get() {
            self.0.end(start.pane);
        }
        Ok(Box::new(NotedShell {
            pane: start.pane,
            card: TestCards.make(start)?,
            record: Rc::clone(&self.0),
        }))
    }
}

#[derive(Debug)]
struct NotedShell {
    pane: PaneId,
    card: Box<dyn EngineShell>,
    record: Rc<ShellsRecord>,
}

impl EngineShell for NotedShell {
    fn resize(&mut self, size: TerminalSize) {
        self.record.resized.borrow_mut().push((self.pane, size));
        self.record.sizes.borrow_mut().insert(self.pane, size);
        self.card.resize(size);
    }

    fn show(&mut self, shown: bool) {
        self.record.shown.borrow_mut().push((self.pane, shown));
        if shown {
            self.record.hidden.borrow_mut().remove(&self.pane);
            if let Some(said) = self.record.said_commands.borrow_mut().get_mut(&self.pane) {
                said.unseen = None;
            }
        } else {
            self.record.hidden.borrow_mut().insert(self.pane);
        }
        self.card.show(shown);
    }

    fn latest(&mut self) -> Latest {
        let ended = self.record.ended.borrow().contains(&self.pane);
        if ended {
            self.record.said_ended.borrow_mut().insert(self.pane);
        }
        let folder = self.record.folders.borrow().get(&self.pane).copied();
        if let Some(folder) = folder {
            let mut said = self.record.said_folders.borrow_mut();
            said.insert(self.pane, folder);
        }
        let facts = self.record.say_commands(self.pane);
        let latest = Latest {
            ended,
            facts: Facts {
                folder: folder.map(|folder| folder.as_bytes().to_vec().into()),
                ..facts
            },
            started: self.record.say_started(self.pane),
            ..self.card.latest()
        };
        let size = self.record.sizes.borrow()[&self.pane];
        let runs = latest.facts.running.is_some();
        match self.record.boxes.borrow_mut().get_mut(&self.pane) {
            Some(said) => said.latest(latest, runs, size),
            None => latest,
        }
    }

    // A card has no prompt, so none is asked for.
    fn branch_is(&mut self, _: BranchTold) {}

    fn changes_are(&mut self, _: ChangesTold) {}

    fn send(&mut self, bytes: Vec<u8>) -> Sent {
        if let Some(said) = self.record.boxes.borrow_mut().get_mut(&self.pane) {
            said.is_sent(&bytes);
        }
        self.record.sent.borrow_mut().push((self.pane, bytes));
        Sent::Taken
    }

    fn line_keys(&self) -> LineKeys {
        KEYS
    }

    fn scroll(&mut self, by: RowsUp) {
        self.record.scrolled.borrow_mut().push((self.pane, by));
    }

    fn rest(&mut self) {
        self.record.rested.borrow_mut().push(self.pane);
    }

    // A card has nothing to select.
    fn select(&mut self, _: Selecting) {}

    fn selected_text(&self) -> Option<String> {
        None
    }

    fn block_offers(&self, _prompt: BlockId) -> Option<BlockOffers> {
        None
    }

    fn block_text(&self, _prompt: BlockId, _part: BlockPart) -> Option<BlockText> {
        None
    }

    fn pick(&mut self, _: Picking) {}

    fn last_ended_block(&self) -> Option<BlockId> {
        None
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        Err(NoClear::NoShell)
    }

    fn signs(&self) -> Signs {
        Signs::default()
    }
}

impl Drop for NotedShell {
    fn drop(&mut self) {
        self.record.dropped.borrow_mut().push(self.pane);
    }
}

// Terminals with no thread and no lock that a test goes on feeding
// once the state holds them, as a shell's own thread would: what is
// fed is on the terminal's screen, and the state knows nothing of it
// until it takes a frame. Each take is noted.
#[derive(Debug, Default)]
pub(crate) struct Desk {
    terminals: RefCell<HashMap<PaneId, Rc<RefCell<Terminal>>>>,
    takes: RefCell<Vec<PaneId>>,
    sent: RefCell<Vec<(PaneId, Vec<u8>)>>,
    answered: RefCell<Vec<(PaneId, Vec<u8>)>>,
    rested: RefCell<Vec<PaneId>>,
    refusing: Cell<bool>,
    // The two keys each shell made from now on says it takes, where they
    // are not `KEYS`.
    keys: Cell<Option<LineKeys>>,
    reads: RefCell<HashMap<PaneId, u64>>,
    reading_keys: RefCell<HashSet<PaneId>>,
    asking: RefCell<HashSet<PaneId>>,
}

impl Desk {
    fn terminal(&self, pane: PaneId) -> Rc<RefCell<Terminal>> {
        Rc::clone(&self.terminals.borrow()[&pane])
    }

    // No program is there to be answered: what one would have been
    // is noted, with the pane whose terminal answered.
    pub(crate) fn feed(&self, pane: PaneId, written: &[u8]) {
        *self.reads.borrow_mut().entry(pane).or_default() += 1;
        let answers = self.terminal(pane).borrow_mut().feed(written);
        if !answers.is_empty() {
            self.answered.borrow_mut().push((pane, answers));
        }
    }

    // What each terminal answered its program since the last look,
    // in the order answered. An answer goes from a shell to its own
    // program and never through the engine, so it is not among
    // what was `sent`.
    pub(crate) fn answered(&self) -> Vec<(PaneId, Vec<u8>)> {
        self.answered.take()
    }

    pub(crate) fn end(&self, pane: PaneId) {
        self.terminal(pane).borrow_mut().end();
    }

    // The program in a pane reads keys as they are pressed from now on, as
    // an editor or an agent does, or no longer.
    pub(crate) fn reads_keys(&self, pane: PaneId, reads_keys: bool) {
        let mut reading = self.reading_keys.borrow_mut();
        if reads_keys {
            reading.insert(pane);
        } else {
            reading.remove(&pane);
        }
    }

    // The program in a pane reads a line and echoes nothing from now on,
    // as a password prompt does, or no longer.
    pub(crate) fn asks_for_a_line(&self, pane: PaneId, asking: bool) {
        let mut asking_now = self.asking.borrow_mut();
        if asking {
            asking_now.insert(pane);
        } else {
            asking_now.remove(&pane);
        }
    }

    // Each terminal whose view was told to rest since the last
    // look.
    pub(crate) fn rested(&self) -> Vec<PaneId> {
        self.rested.take()
    }

    // Whether every shell refuses what it is sent from now on, as
    // one does whose program is not reading: nothing refused is
    // among what was `sent`.
    pub(crate) fn refuse(&self, refusing: bool) {
        self.refusing.set(refusing);
    }

    pub(crate) fn takes_a_line_by(&self, keys: LineKeys) {
        self.keys.set(Some(keys));
    }

    // How many rows a pane's terminal was last told it has.
    pub(crate) fn rows(&self, pane: PaneId) -> u16 {
        self.terminal(pane).borrow().size().rows
    }

    // The panes a frame was taken of since the last look.
    pub(crate) fn takes(&self) -> Vec<PaneId> {
        self.takes.take()
    }

    // What each terminal's program would have been sent since the
    // last look, in the order sent.
    pub(crate) fn sent(&self) -> Vec<(PaneId, Vec<u8>)> {
        self.sent.take()
    }
}

#[derive(Debug)]
struct OnTheDesk {
    pane: PaneId,
    terminal: Rc<RefCell<Terminal>>,
    desk: Rc<Desk>,
}

impl EngineShell for OnTheDesk {
    fn resize(&mut self, size: TerminalSize) {
        self.terminal
            .borrow_mut()
            .resize_in_pane(size.grid, size.heights);
    }

    fn show(&mut self, _shown: bool) {}

    fn latest(&mut self) -> Latest {
        self.desk.takes.borrow_mut().push(self.pane);
        self.terminal.borrow_mut().latest()
    }

    fn branch_is(&mut self, told: BranchTold) {
        self.terminal.borrow_mut().branch_is(told);
    }

    fn changes_are(&mut self, told: ChangesTold) {
        self.terminal.borrow_mut().changes_are(told);
    }

    fn send(&mut self, bytes: Vec<u8>) -> Sent {
        if self.desk.refusing.get() {
            return Sent::Refused;
        }
        self.desk.sent.borrow_mut().push((self.pane, bytes));
        Sent::Taken
    }

    fn line_keys(&self) -> LineKeys {
        self.desk.keys.get().unwrap_or(KEYS)
    }

    fn scroll(&mut self, by: RowsUp) {
        self.terminal.borrow_mut().scroll(by);
    }

    fn rest(&mut self) {
        self.desk.rested.borrow_mut().push(self.pane);
        self.terminal.borrow_mut().rest();
    }

    fn select(&mut self, what: Selecting) {
        self.terminal.borrow_mut().select(what);
    }

    fn selected_text(&self) -> Option<String> {
        self.terminal.borrow().selected_text()
    }

    fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        self.terminal.borrow().block_offers(prompt)
    }

    fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        self.terminal.borrow().block_text(prompt, part)
    }

    fn pick(&mut self, what: Picking) {
        self.terminal.borrow_mut().pick(what);
    }

    fn last_ended_block(&self) -> Option<BlockId> {
        self.terminal.borrow().last_ended_block()
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        self.terminal.borrow_mut().clear()
    }

    // The reads are counted as a session's are, at each feed. Whether a
    // program reads keys is the system's to say, and here the test's.
    fn signs(&self) -> Signs {
        Signs {
            reads: self
                .desk
                .reads
                .borrow()
                .get(&self.pane)
                .copied()
                .unwrap_or(0),
            reads_keys: self.desk.reading_keys.borrow().contains(&self.pane)
                || self.desk.asking.borrow().contains(&self.pane),
            asks_for_a_line: self.desk.asking.borrow().contains(&self.pane),
        }
    }
}

#[derive(Debug)]
pub(crate) struct DeskShells {
    desk: Rc<Desk>,
    // What each shell signs its marks with, where they send any.
    nonce: Option<Nonce>,
}

impl DeskShells {
    pub(crate) fn new() -> (Self, Rc<Desk>) {
        Self::signed(None)
    }

    pub(crate) fn signed(nonce: Option<Nonce>) -> (Self, Rc<Desk>) {
        let desk = Rc::new(Desk::default());
        let shells = Self {
            desk: Rc::clone(&desk),
            nonce,
        };
        (shells, desk)
    }
}

impl MakeShell for DeskShells {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let setup = match &self.nonce {
            Some(nonce) => start.setup.clone().with_nonce(nonce.clone()),
            None => start.setup.clone(),
        };
        let terminal = Rc::new(RefCell::new(Terminal::in_pane(
            start.size.grid,
            start.size.heights,
            setup,
        )));
        self.desk
            .terminals
            .borrow_mut()
            .insert(start.pane, Rc::clone(&terminal));
        Ok(Box::new(OnTheDesk {
            pane: start.pane,
            terminal,
            desk: Rc::clone(&self.desk),
        }))
    }
}
