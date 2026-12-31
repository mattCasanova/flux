// Draws the app itself with no window and writes it as a PNG, so what
// Flux looks like can be seen, by a person or an agent, without
// running it or recording the screen. Nothing of the person's is
// read: the settings are the defaults, but for one scene's line
// height, the theme and the keys the built-in ones, and the home
// folder a made-up one.
//
//     cargo run -p flux-engine --example picture -- target/pictures/tabs.png tabs
//
// A number after the scene is the size of Flux's own text (`[ui]
// font_size`), which all Flux shows but the terminal's text grows with:
//
//     cargo run -p flux-engine --example picture -- target/pictures/large.png tabs 19.5

mod headers;
mod menus;
mod rows;

use std::cell::{Cell, RefCell};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use flux_cells::CursorShape;
use flux_clipboard::{ClipboardError, Held};
use flux_config::{Config, CursorStyle, WriteError};
use flux_engine::{
    BranchAsked, ChangesAsked, ChangesRead, CompletionAsked, DetailAsked, EngineBranches,
    EngineChanges, EngineClipboard, EngineCompletions, EngineHistory, EnginePaths, EngineShell,
    FaceNamed, Handed, Lens, MakeShell, News, NoShell, NotSaved, PaneRules, PathsAsked, Router,
    Sent, ShellStart, Signs, StateStart, TestCards, WindowShape,
};
use flux_font::{Families, Measure as _, TerminalFace, Weight};
use flux_history::Entry;
use flux_input::{Button, Composing, Input, NamedKey, Press, Wheel};
use flux_keys::{Action, Keymap};
use flux_math::num::{usize_from_u32, whole_pixels};
use flux_math::{GridSize, PixelSize, Point, RowsUp, Scale, Size, TerminalSize};
use flux_mux::{PaneId, Tab};
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, Changed, ChangesTold, Latest, NoClear,
    Picking, Selecting,
};
use flux_renderer::Renderer;
use flux_shell::LineKeys;
use flux_terminal::Terminal;
use flux_testscene::{HOME, KEYBOARD, TERMINAL_FONT, named, typed};
use flux_theme::{DEFAULT_THEME, Themes};
use flux_views::TerminalStyle;

// A Retina screen's, so the picture is as sharp as the window there.
// The day of every picture, in seconds since 1970.
const TODAY: u64 = 1_800_000_000;
const SCALE: Scale = Scale(2.0);
// A Mac's: its three buttons cover the title bar's first 78 points.
// No window is here to draw them, so that much of the bar is empty.
const BUTTONS_WIDTH: f32 = 78.0;
const DEFAULT_SCENE: &str = "start";
const VIM_SCENE: &str = "vim";
const NO_SHELL_SCENE: &str = "no-shell";
const SCROLLBACK_SCENE: &str = "scrollback";
// The pane a program prints in, of fewer rows than it prints, and
// the pane the window is then made tall enough for.
const SCROLLBACK_SIZE: GridSize = GridSize {
    columns: 80,
    rows: 12,
};
const SCROLLBACK_TALLER: GridSize = GridSize {
    columns: 80,
    rows: 30,
};
const SCROLLBACK_LINES: u16 = 30;
// The same pane and the same lines, with the wheel turned up over
// the pane: five rows and a half, as a trackpad stops anywhere, so
// the pane's first row is half off its top.
const SCROLLED_SCENE: &str = "scrolled";
const SCROLLED_UP: Wheel = Wheel::Lines { x: 0.0, y: 5.5 };
// Over the one pane of that window, whose sidebar and title bar
// are the default ones.
const ON_THE_PANE: Point = Point::new(500.0, 120.0);
// Lines to tell apart once they have left the screen and are drawn
// again from what Flux keeps: one in a color, and one longer than
// the pane is wide.
const SCROLLBACK_RED_LINE: u16 = 5;
const SCROLLBACK_LONG_LINE: u16 = 8;
// A picture made of block elements, on a background its program
// set: Claude Code's mascot, which is where they were seen drawn
// wrong. Once with the default settings' lines, and once with lines
// three times the text's size apart, where a font's own block is a
// thin band across the middle of its cell.
const MASCOT_SCENE: &str = "mascot";
const MASCOT_TALL_SCENE: &str = "mascot-tall";
const TALL_LINE_HEIGHT: f32 = 3.0;
const MASCOT_SIZE: GridSize = GridSize {
    columns: 40,
    rows: 7,
};
const MASCOT: &str = concat!(
    "$ ./mascot\r\n",
    "\x1b[38;2;215;119;87;48;2;60;64;90m",
    " ▐▛███▜▌ \r\n",
    "▝▜█████▛▘\r\n",
    "  ▘▘ ▝▝  \x1b[m\r\n",
    "shades \x1b[38;2;215;119;87;48;2;60;64;90m░░▒▒▓▓██\x1b[m\r\n",
    "$ ",
);
// The borders programs draw: a framed table and a rounded box, then
// one of each other stroke. At the same two line heights.
const BOXES_SCENE: &str = "boxes";
const BOXES_TALL_SCENE: &str = "boxes-tall";
const BOXES_SIZE: GridSize = GridSize {
    columns: 48,
    rows: 12,
};
const BOXES: &str = concat!(
    "$ ./boxes\r\n",
    "┌───────┬───────┐  \x1b[36m╭───────────────╮\x1b[m\r\n",
    "│ name  │ size  │  \x1b[36m│\x1b[m a rounded box \x1b[36m│\x1b[m\r\n",
    "├───────┼───────┤  \x1b[36m│\x1b[m of two lines  \x1b[36m│\x1b[m\r\n",
    "│ a.txt │    12 │  \x1b[36m╰───────────────╯\x1b[m\r\n",
    "│ b.txt │   340 │  ┄┄┄┄┄┅┅┅┅┅╌╌╌╌╌╍╍╍╍╍\r\n",
    "└───────┴───────┘\r\n",
    "┏━━━┳━━━┓ ╔═══╦═══╗ ╒═══╤═══╕ ┎───┰───┒ ┆ ┇\r\n",
    "┣━━━╋━━━┫ ╠═══╬═══╣ ╞═══╪═══╡ ┠───╂───┨ ┆ ┇\r\n",
    "┗━━━┻━━━┛ ╚═══╩═══╝ ╘═══╧═══╛ ┖───┸───┚ ┆ ┇\r\n",
    "$ ",
);
// Words of characters two cells wide among letters, in a frame
// whose lines show where a column is off. The cursor is left on the
// second cell of the last `世`, and the `界` after it has lost its
// second to an erase.
const WIDE_SCENE: &str = "wide";
const WIDE_SIZE: GridSize = GridSize {
    columns: 48,
    rows: 12,
};
const WIDE: &str = concat!(
    "$ ./hello\r\n",
    "┌──────────┬────────────┬───────┐\r\n",
    "│ language │ word       │ means │\r\n",
    "├──────────┼────────────┼───────┤\r\n",
    "│ Chinese  │ 世界，你好 │ hello │\r\n",
    "│ Japanese │ こんにちは │ hello │\r\n",
    "│ Korean   │ 안녕하세요 │ hello │\r\n",
    "│ mixed    │ \x1b[44mgo 東京 go\x1b[m │ \x1b[1m大\x1b[m \x1b[3m小\x1b[m │\r\n",
    "└──────────┴────────────┴───────┘\r\n",
    "$ echo 世界go\x1b[3D\x1b[X\x1b[2D",
);
// What a Mac says once it has no PTY left to open.
const NO_PTY_LEFT: &str = "no PTY could be opened: Device not configured (os error 6)";
// A real vim, recorded: what it wrote from its start to its end.
// `flux-screenbuffer`'s tests say how it was made (`vim.rs`).
const VIM_TAPE: &[u8] = include_bytes!("../../../flux-screenbuffer/tests/tapes/vim-80x24.bin");
// The size vim was recorded at, which it draws for: its last line
// goes on row 24 wherever the screen ends.
const VIM_SIZE: GridSize = GridSize {
    columns: 80,
    rows: 24,
};
// Vim hides the cursor for the last time just before it draws the
// `:q` that ends it: up to there, it is at rest with the file shown.
const VIM_HIDES_THE_CURSOR: &[u8] = b"\x1b[?25l";
// In the default window, with the sidebar as the settings start it.
const ON_THE_SEARCH_FIELD: Point = Point::new(100.0, 51.0);

// What each fills its pane with is all there is to see.
const SCENES_WITH_NO_STEP: [&str; 6] = [
    MASCOT_SCENE,
    MASCOT_TALL_SCENE,
    BOXES_SCENE,
    BOXES_TALL_SCENE,
    WIDE_SCENE,
    // Vim with a file of four lines open, as a real one drew it.
    VIM_SCENE,
];

enum Step {
    Run(Action),
    Give(Input),
    Tell(News),
    // To what the last Tab asked.
    Answer,
    // Every pane's shell has something new.
    HearOfAll,
    // The window made the size whose one pane holds this.
    Hold(GridSize),
    // git says this is changed, of the prompt it was last asked of.
    Count(Changed),
}

// What fills each pane of a scene. No scene starts a shell.
#[derive(Clone, Debug)]
enum Fills {
    TestCards,
    // No shell can be started, for this reason.
    Nothing(&'static str),
    // A terminal with no thread, fed these bytes, in a window whose
    // one pane is this size.
    Fed(Vec<u8>, GridSize),
    // The same for each pane in the order they are opened, in panes of
    // whatever size they are, by shells that send marks.
    Sessions(Vec<headers::Session>),
}

impl Fills {
    // The size the first pane is to be, where what fills it was
    // written for one.
    const fn written_for(&self) -> Option<GridSize> {
        match self {
            Self::TestCards | Self::Nothing(_) | Self::Sessions(_) => None,
            Self::Fed(_, size) => Some(*size),
        }
    }
}

// A shell with no thread and no lock: the terminal itself behind
// what the engine asks of a shell.
#[derive(Debug)]
struct Threadless {
    terminal: Terminal,
    // What is written once its pane is no longer on screen.
    behind: Vec<headers::Piece>,
    // The takes made here to know each prompt, as some things are given once.
    said: Vec<Latest>,
    reads_keys: bool,
}

impl Threadless {
    const fn new(terminal: Terminal) -> Self {
        Self {
            terminal,
            behind: Vec::new(),
            said: Vec::new(),
            reads_keys: false,
        }
    }
}

// Each piece, and the branch of the prompt it left. What was taken on the way
// is given back.
fn write(terminal: &mut Terminal, pieces: Vec<headers::Piece>) -> Vec<Latest> {
    let mut taken = Vec::new();
    for piece in pieces {
        // What is changed is told while the prompt waits, as git says it:
        // a prompt whose command has begun takes none.
        let (opens, rest) = piece.written.split_at(headers::prompt_ends(&piece.written));
        // No program is there to be answered.
        let _answers = terminal.feed(opens.as_bytes());
        let latest = terminal.latest();
        let prompt = latest.facts.prompt.clone();
        taken.push(latest);
        if let Some((prompt, folder)) =
            prompt.and_then(|prompt| Some((prompt.block, prompt.folder?)))
        {
            terminal.changes_are(ChangesTold {
                prompt,
                folder: folder.clone(),
                changes: piece.changes,
            });
            terminal.branch_is(BranchTold {
                prompt,
                folder,
                branch: piece.branch.map(|name| name.as_bytes().to_vec().into()),
            });
        }
        let _to_nobody = terminal.feed(rest.as_bytes());
        taken.push(terminal.latest());
    }
    // The frame is the engine's to take.
    let _answers = terminal.feed(b"\x1b[m");
    taken
}

impl EngineShell for Threadless {
    fn resize(&mut self, size: TerminalSize) {
        self.terminal.resize_in_pane(size.grid, size.heights);
    }

    fn show(&mut self, shown: bool) {
        if !shown {
            let more = write(&mut self.terminal, std::mem::take(&mut self.behind));
            self.said.extend(more);
        }
    }

    fn latest(&mut self) -> Latest {
        let mut latest = self.terminal.latest();
        let before = std::mem::take(&mut self.said).into_iter();
        let (started, names): (Vec<_>, Vec<_>) =
            before.map(|take| (take.started, take.names)).unzip();
        latest.started.splice(..0, started.into_iter().flatten());
        latest.names = latest.names.or_else(|| names.into_iter().flatten().last());
        latest
    }

    fn branch_is(&mut self, told: BranchTold) {
        self.terminal.branch_is(told);
    }

    fn changes_are(&mut self, told: ChangesTold) {
        self.terminal.changes_are(told);
    }

    // No program is there to read it.
    fn send(&mut self, _: Vec<u8>) -> Sent {
        Sent::Taken
    }

    fn line_keys(&self) -> LineKeys {
        LineKeys::PLAIN
    }

    fn scroll(&mut self, by: RowsUp) {
        self.terminal.scroll(by);
    }

    fn rest(&mut self) {
        self.terminal.rest();
    }

    fn select(&mut self, what: Selecting) {
        self.terminal.select(what);
    }

    fn selected_text(&self) -> Option<String> {
        self.terminal.selected_text()
    }

    fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        self.terminal.block_offers(prompt)
    }

    fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        self.terminal.block_text(prompt, part)
    }

    fn pick(&mut self, what: Picking) {
        self.terminal.pick(what);
    }

    fn last_ended_block(&self) -> Option<BlockId> {
        self.terminal.last_ended_block()
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        self.terminal.clear()
    }

    // Nothing is written after a scene's steps, so every look is a quiet
    // one.
    fn signs(&self) -> Signs {
        Signs {
            reads: 0,
            reads_keys: self.reads_keys,
            asks_for_a_line: false,
        }
    }
}

// Makes each pane's shell, and notes the size the last was made at.
#[derive(Debug)]
struct Shells {
    fills: Fills,
    made_at: Rc<Cell<Option<GridSize>>>,
}

impl MakeShell for Shells {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        self.made_at.set(Some(start.size.grid));
        match &mut self.fills {
            Fills::TestCards => TestCards.make(start),
            Fills::Nothing(why) => Err(NoShell::new(&**why)),
            Fills::Fed(written, _) => {
                let mut terminal =
                    Terminal::in_pane(start.size.grid, start.size.heights, start.setup.clone());
                // No program is there to be answered.
                let _answers = terminal.feed(written);
                Ok(Box::new(Threadless::new(terminal)))
            }
            Fills::Sessions(written) => {
                if written.is_empty() {
                    return Err(NoShell::new("the scene opens more panes than it fills"));
                }
                let session = written.remove(0);
                let setup = start.setup.clone().with_nonce(headers::nonce());
                let mut terminal = Terminal::in_pane(start.size.grid, start.size.heights, setup);
                let said = write(&mut terminal, session.pieces);
                Ok(Box::new(Threadless {
                    terminal,
                    behind: session.behind,
                    said,
                    reads_keys: session.reads_keys,
                }))
            }
        }
    }
}

// A picture reads nothing of the person's, their clipboard least
// of all: this one holds nothing, and no scene pastes.
#[derive(Debug)]
struct NothingCopied;

impl EngineClipboard for NothingCopied {
    fn read(&mut self) -> Result<Held, ClipboardError> {
        Ok(Held::Nothing)
    }

    fn write(&mut self, _: String) -> Result<(), ClipboardError> {
        Ok(())
    }
}

// The sessions say their branches themselves: no disk is asked.
#[derive(Debug)]
struct NobodyLooks;

impl EngineBranches for NobodyLooks {
    fn ask(&mut self, _: BranchAsked) {}
}

// What a Tab asked, what git was asked, and what the disk was asked of a
// menu's row, for the scene to answer.
#[derive(Clone, Debug, Default)]
struct Wanted(
    Rc<RefCell<Vec<CompletionAsked>>>,
    Rc<RefCell<Vec<ChangesAsked>>>,
    Rc<RefCell<Vec<DetailAsked>>>,
);

impl EnginePaths for Wanted {
    fn look_at(&mut self, _: PathsAsked, _: Instant) {}

    fn look_closely(&mut self, asked: DetailAsked, _: Instant) {
        self.2.borrow_mut().push(asked);
    }
}

impl EngineChanges for Wanted {
    fn ask(&mut self, asked: ChangesAsked) {
        self.1.borrow_mut().push(asked);
    }
}

impl EngineCompletions for Wanted {
    fn look_up(&mut self, asked: CompletionAsked, _: Instant) {
        self.0.borrow_mut().push(asked);
    }
}

// Nothing run here is kept.
#[derive(Debug)]
struct NobodyKeeps;

impl EngineHistory for NobodyKeeps {
    fn keep(&mut self, _: Entry) {}

    fn read_again(&mut self) {}
}

// The second of the three in front.
const fn three_tabs() -> [Step; 3] {
    [
        Step::Run(Action::NewTab),
        Step::Run(Action::NewTab),
        Step::Run(Action::PrevTab),
    ]
}

const FONTS_INSTALLED: [&str; 14] = [
    "American Typewriter",
    "Avenir",
    "Avenir Next",
    "Baskerville",
    "Courier New",
    "Didot",
    "Futura",
    "Georgia",
    "Helvetica",
    "Helvetica Neue",
    "Menlo",
    "New York",
    "Optima",
    "Palatino",
];
const FONTS_LOOKED_FOR: &str = "ne";

// The settings page in a tab of its own, its second row with the keys.
const fn settings_page() -> [Step; 3] {
    [
        Step::Run(Action::OpenSettings),
        Step::Give(Input::Key(named(NamedKey::ArrowDown))),
        Step::Give(Input::Key(named(NamedKey::ArrowDown))),
    ]
}

// Its second section, with the list of themes open under the theme's row.
fn settings_themes() -> Vec<Step> {
    let key = |key| Step::Give(Input::Key(named(key)));
    vec![
        Step::Tell(News::Themes(Themes::built_in().listed().into())),
        Step::Run(Action::OpenSettings),
        key(NamedKey::Tab),
        key(NamedKey::ArrowDown),
        key(NamedKey::Enter),
        key(NamedKey::ArrowDown),
        key(NamedKey::ArrowDown),
    ]
}

// Its second section with no list open: the theme's row, then a row for
// each color. The third row's code is being typed over, and its swatch is
// the color typed so far.
fn settings_colors() -> Vec<Step> {
    let key = |key| Step::Give(Input::Key(named(key)));
    let down = || key(NamedKey::ArrowDown);
    let code = "ff8800".chars();
    [
        Step::Tell(News::Themes(Themes::built_in().listed().into())),
        Step::Run(Action::OpenSettings),
        key(NamedKey::Tab),
        down(),
        down(),
        down(),
        key(NamedKey::Enter),
    ]
    .into_iter()
    .chain(code.map(|digit| Step::Give(Input::Key(typed(&digit.to_string())))))
    .collect()
}

// Its fifth section, with the list of fonts open under the row of Flux's
// own: more than are seen at once, so it has a field, and what is typed
// there leaves the families with it in their names.
fn settings_fonts() -> Vec<Step> {
    let key = |key| Step::Give(Input::Key(named(key)));
    let installed = Families {
        every: FONTS_INSTALLED.map(str::to_owned).into(),
        monospace: Vec::new(),
    };
    let to_the_row = [
        Step::Tell(News::Fonts(installed.into())),
        Step::Run(Action::OpenSettings),
        key(NamedKey::Tab),
        key(NamedKey::Tab),
        key(NamedKey::Tab),
        key(NamedKey::Tab),
        key(NamedKey::ArrowDown),
        key(NamedKey::ArrowDown),
        key(NamedKey::Enter),
    ];
    let looked_for = FONTS_LOOKED_FOR.chars();
    to_the_row
        .into_iter()
        .chain(looked_for.map(|letter| Step::Give(Input::Key(typed(&letter.to_string())))))
        .collect()
}

fn scenes() -> Vec<(&'static str, Vec<Step>)> {
    vec![
        (DEFAULT_SCENE, vec![]),
        ("tabs", three_tabs().into()),
        // The same tabs with the sidebar as a rail, each icon where
        // the full panel has it.
        (
            "rail",
            three_tabs()
                .into_iter()
                .chain([Step::Run(Action::SidebarRail)])
                .collect(),
        ),
        (
            "panes",
            vec![Step::Run(Action::SplitRight), Step::Run(Action::SplitDown)],
        ),
        // The third is refused: in the default window the pane in
        // focus is by then too narrow to halve.
        (
            "notice",
            vec![
                Step::Run(Action::SplitRight),
                Step::Run(Action::SplitRight),
                Step::Run(Action::SplitRight),
            ],
        ),
        ("settings", settings_page().into()),
        ("settings-themes", settings_themes()),
        ("settings-colors", settings_colors()),
        ("settings-fonts", settings_fonts()),
        // What the thread that writes the settings file tells when
        // the file is one it may not change.
        (
            "save-failed",
            vec![Step::Tell(News::NotSaved(NotSaved {
                changes: vec![flux_config::rows::SIDEBAR_WIDTH.set_to(300.0)],
                cause: WriteError::ReadOnly,
            }))],
        ),
        // An input method at work in the search field, as none can
        // be pressed here: two letters typed, then four being
        // composed, of which it marks the last two.
        (
            "composing",
            vec![
                Step::Give(Input::PointerMoved(ON_THE_SEARCH_FIELD)),
                Step::Give(Input::Button {
                    button: Button::Left,
                    press: Press::Pressed,
                }),
                Step::Give(Input::Key(typed("f"))),
                Step::Give(Input::Key(typed("l"))),
                Step::Give(Input::Composing(Composing {
                    text: "にほんご".to_owned(),
                    marked: Some(6..12),
                })),
            ],
        ),
        // No shell can be started: the one pane stays and says why,
        // and a split that then fails is closed, with a notice.
        (NO_SHELL_SCENE, vec![Step::Run(Action::SplitRight)]),
        // A program printed more lines than its pane has rows, and
        // the window is then made taller: the lines that had left
        // the screen are drawn above it, from what Flux keeps.
        (SCROLLBACK_SCENE, vec![Step::Hold(SCROLLBACK_TALLER)]),
        // The same lines in the same pane, and the wheel turned up
        // over it, to between two rows: the lines that had left the
        // screen are drawn from what Flux keeps, the first of them
        // half off the pane's top and the last half off its foot.
        (
            SCROLLED_SCENE,
            vec![
                Step::Give(Input::PointerMoved(ON_THE_PANE)),
                Step::Give(Input::Wheel(SCROLLED_UP)),
            ],
        ),
    ]
}

// What a shell and a program that counts would have written: the
// command, its lines, and the prompt again.
fn counted() -> Vec<u8> {
    let mut written = b"$ ./count\r\n".to_vec();
    for number in 1..=SCROLLBACK_LINES {
        let line = match number {
            SCROLLBACK_RED_LINE => format!("\x1b[31mline {number}, in red\x1b[m"),
            SCROLLBACK_LONG_LINE => format!(
                "line {number}, longer than the pane is wide: {}",
                "it goes on and on, ".repeat(5)
            ),
            _ => format!("line {number}"),
        };
        written.extend_from_slice(line.as_bytes());
        written.extend_from_slice(b"\r\n");
    }
    written.extend_from_slice(b"$ ");
    written
}

fn fills_of(scene: &str) -> Result<Fills, Box<dyn Error>> {
    if rows::SCENES.contains(&scene) {
        return Ok(Fills::Sessions(rows::sessions()));
    }
    if let Some(scene) = one_of(&menus::SCENES, scene) {
        return Ok(Fills::Sessions(menus::sessions(scene)));
    }
    if let Some(scene) = header_scene(scene) {
        return Ok(Fills::Sessions(headers::sessions(scene)));
    }
    if scene == NO_SHELL_SCENE {
        return Ok(Fills::Nothing(NO_PTY_LEFT));
    }
    if scene == SCROLLBACK_SCENE || scene == SCROLLED_SCENE {
        return Ok(Fills::Fed(counted(), SCROLLBACK_SIZE));
    }
    if scene == MASCOT_SCENE || scene == MASCOT_TALL_SCENE {
        return Ok(Fills::Fed(MASCOT.as_bytes().to_vec(), MASCOT_SIZE));
    }
    if scene == BOXES_SCENE || scene == BOXES_TALL_SCENE {
        return Ok(Fills::Fed(BOXES.as_bytes().to_vec(), BOXES_SIZE));
    }
    if scene == WIDE_SCENE {
        return Ok(Fills::Fed(WIDE.as_bytes().to_vec(), WIDE_SIZE));
    }
    if scene != VIM_SCENE {
        return Ok(Fills::TestCards);
    }
    let at_rest = VIM_TAPE
        .windows(VIM_HIDES_THE_CURSOR.len())
        .rposition(|bytes| bytes == VIM_HIDES_THE_CURSOR)
        .and_then(|end| VIM_TAPE.get(..end))
        .ok_or("the tape has no vim at rest in it")?;
    Ok(Fills::Fed(at_rest.to_vec(), VIM_SIZE))
}

fn header_scene(scene: &str) -> Option<&str> {
    one_of(&headers::SCENES, scene)
}

// Which of some scenes a name is, at whichever line height.
fn one_of<'a>(scenes: &[&str], scene: &'a str) -> Option<&'a str> {
    let plain = scene.strip_suffix(headers::TALL).unwrap_or(scene);
    scenes.contains(&plain).then_some(plain)
}

fn config_of(scene: &str) -> Config {
    let mut config = Config::default();
    if scene.ends_with(headers::TALL) {
        config.font.line_height = TALL_LINE_HEIGHT;
    }
    config.footer.muted = scene == headers::BOX_MUTED;
    config
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(path) = args.next().map(PathBuf::from) else {
        say(
            "usage: cargo run -p flux-engine --example picture -- <file.png> [scene] [ui size] [ui weight]",
        );
        return ExitCode::FAILURE;
    };
    let scene = args.next().map_or_else(
        || DEFAULT_SCENE.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let ui_size = args.next().map(|size| size.to_string_lossy().into_owned());
    let ui_weight = args
        .next()
        .map(|weight| weight.to_string_lossy().into_owned());
    match picture(&path, &scene, ui_size.as_deref(), ui_weight.as_deref()) {
        Ok(()) => {
            say(&format!("wrote {}", path.display()));
            ExitCode::SUCCESS
        }
        Err(error) => {
            let mut links = vec![error.to_string()];
            let mut cause = error.source();
            while let Some(link) = cause {
                links.push(link.to_string());
                cause = link.source();
            }
            say(&format!("no picture: {}", links.join(": ")));
            ExitCode::FAILURE
        }
    }
}

// What the engine hands with each call: the renderer as both who
// measures, through the camera's lens, and who says the cell in pixels,
// and the one moment.
fn handed<'a>(lens: &'a Lens<'_>, renderer: &'a Renderer, now: Instant) -> Handed<'a> {
    Handed {
        text: lens,
        pixels: renderer,
        now,
        date: SystemTime::UNIX_EPOCH + Duration::from_secs(TODAY),
        zoom: lens.zoom(),
    }
}

// The settings of a scene, with Flux's own text at the size asked for.
fn settings_of(scene: &str, ui_size: Option<&str>) -> Result<Config, Box<dyn Error>> {
    let mut config = config_of(scene);
    if let Some(size) = ui_size {
        config.ui.font_size = size
            .parse()
            .map_err(|error| format!("\"{size}\" is no size for Flux's own text: {error}"))?;
    }
    Ok(config)
}

// The command of one scene has run for a while by then, and the rail of
// another is on its way open.
fn drawn_at(scene: &str, now: Instant) -> Instant {
    match header_scene(scene) {
        Some(headers::RUNNING | headers::BOX_RUNNING) => now + headers::RUNS_FOR,
        _ if scene == rows::OPENING => now + rows::OPENS_FOR,
        _ if rows::SCENES.contains(&scene) => now + rows::LOOKED_AT_AFTER,
        _ => now,
    }
}

// How heavy Flux's own text is drawn, by the word the settings file has.
fn weight_of(word: Option<&str>) -> Result<Weight, Box<dyn Error>> {
    match word {
        None | Some("normal") => Ok(Weight::Regular),
        Some("semibold") => Ok(Weight::Semibold),
        Some("bold") => Ok(Weight::Bold),
        Some(other) => Err(format!("\"{other}\" is no weight for Flux's own text").into()),
    }
}

fn picture(
    path: &Path,
    scene: &str,
    ui_size: Option<&str>,
    ui_weight: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let fills = fills_of(scene)?;
    let config = settings_of(scene, ui_size)?;
    let camera = FaceNamed::of(&config).camera();
    let terminal = TerminalFace {
        family: &config.font.family,
        line_spacing: config.font.line_height,
    };
    let mut renderer = Renderer::headless(pixels_of(config.window.size), SCALE, terminal)?;
    let _heavier = renderer.set_interface_weight(weight_of(ui_weight)?);
    let steps = steps_of(scene, renderer.cell(TERMINAL_FONT.size).height)?;
    let made_at = Rc::new(Cell::new(None));
    // One moment for every step and for the draw, so a notice a step
    // put up is still showing in the picture.
    let now = Instant::now();
    let written_for = fills.written_for();
    let size = match written_for {
        None => camera.size(config.window.size),
        Some(wanted) => {
            let lens = camera.lens(&renderer);
            let size = window_holding(wanted, &config, handed(&lens, &renderer, now))?;
            renderer.resize(pixels_of(size));
            size
        }
    };
    let tabs = Wanted::default();
    let shells = Shells {
        fills,
        made_at: Rc::clone(&made_at),
    };
    let mut router = Router::new(
        start(&config, size, shells, tabs.clone())?,
        handed(&camera.lens(&renderer), &renderer, now),
    );
    if let Some(wanted) = written_for
        && made_at.get() != Some(wanted)
    {
        return Err(format!(
            "the pane holds {:?}, and what fills it was written for {wanted:?}",
            made_at.get()
        )
        .into());
    }
    take_steps(
        steps,
        &mut router,
        (&mut renderer, now),
        (&tabs, scene),
        &config,
    )?;
    let _changed = router.tick(drawn_at(scene, now));
    let lens = camera.lens(&renderer);
    let handed = handed(&lens, &renderer, drawn_at(scene, now));
    let list = router.draw_list(handed).zoomed(camera.zoom());
    let frame = renderer.capture(router.theme().background, &list)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    frame.write_png(path)?;
    Ok(())
}

// All at the one moment.
fn take_steps(
    steps: Vec<Step>,
    router: &mut Router,
    (renderer, now): (&mut Renderer, Instant),
    (tabs, scene): (&Wanted, &str),
    config: &Config,
) -> Result<(), Box<dyn Error>> {
    let camera = FaceNamed::of(config).camera();
    for step in steps {
        let lens = camera.lens(&*renderer);
        let handed = handed(&lens, renderer, now);
        match step {
            Step::Run(action) => router.run(action, handed),
            Step::Give(input) => {
                let _changed = router.input(camera.input(input), handed);
            }
            Step::Tell(news) => {
                let _changed = router.hear(news, handed);
            }
            Step::Answer => {
                let asked = tabs.0.take().pop().ok_or("no Tab asked anything")?;
                let _changed = router.hear(menus::answer(scene, &asked), handed);
            }
            Step::HearOfAll => hear_of_all(router, handed),
            Step::Count(changes) => {
                let asked = tabs.1.take().pop().ok_or("git was asked nothing")?;
                let read = ChangesRead {
                    pane: asked.pane,
                    told: ChangesTold {
                        prompt: asked.prompt,
                        folder: asked.folder,
                        changes: Some(changes),
                    },
                };
                let _changed = router.hear(News::Changes(read), handed);
            }
            Step::Hold(wanted) => {
                let holding = window_holding(wanted, config, handed)?;
                renderer.resize(pixels_of(holding));
                let resized = camera.lens(&*renderer);
                router.resize(holding, self::handed(&resized, renderer, now));
            }
        }
        // What a step left a menu standing on is looked at before the next.
        let after = camera.lens(&*renderer);
        for asked in tabs.2.take() {
            let at_once = self::handed(&after, renderer, now);
            let _changed = router.hear(menus::looked_at(asked), at_once);
        }
    }
    Ok(())
}

fn hear_of_all(router: &mut Router, handed: Handed<'_>) {
    let tabs = router.tabs().tabs().iter();
    let panes: Vec<PaneId> = tabs.flat_map(Tab::pane_ids).collect();
    for pane in panes {
        let _changed = router.hear(News::Shell(pane), handed);
    }
}

const fn pixels_of(size: Size) -> PixelSize {
    PixelSize {
        width: whole_pixels(SCALE.pixels(size.width)),
        height: whole_pixels(SCALE.pixels(size.height)),
    }
}

fn start(
    config: &Config,
    size: Size,
    shells: Shells,
    wanted: Wanted,
) -> Result<StateStart, Box<dyn Error>> {
    Ok(StateStart {
        window: WindowShape {
            size,
            buttons_width: BUTTONS_WIDTH,
        },
        keymap: Keymap::defaults(),
        keyboard: KEYBOARD,
        home: Some(PathBuf::from(HOME)),
        theme: Themes::built_in().load(DEFAULT_THEME)?.theme,
        theme_named: None,
        sidebar: config.sidebar,
        padding: config.window.padding,
        face: FaceNamed::of(&Config::default()),
        // The default settings' text, as the renderer's face is.
        terminal: TerminalStyle::new(TERMINAL_FONT)
            .with_bold_is_bright(config.theme.bold_is_bright)
            .with_cursor(match config.cursor.style {
                CursorStyle::Block => CursorShape::Block,
                CursorStyle::Underline => CursorShape::Underline,
            }),
        scrollback_lines: usize_from_u32(config.scrollback.lines),
        rules: PaneRules::of(config),
        footer: config.footer,
        keeps_tabs: config.session.restore,
        // Where the settings page says they are saved: nothing is.
        settings_file: Some(Path::new(HOME).join(".config/flux/config.toml")),
        shells: Box::new(shells),
        clipboard: Box::new(NothingCopied),
        branches: Box::new(NobodyLooks),
        changes: Box::new(wanted.clone()),
        completions: Box::new(wanted.clone()),
        paths: Box::new(wanted),
        history: Box::new(NobodyKeeps),
    })
}

// The window whose one pane holds `wanted`: the default window,
// wider and taller by the cells its pane is short of that.
fn window_holding(
    wanted: GridSize,
    config: &Config,
    handed: Handed<'_>,
) -> Result<Size, Box<dyn Error>> {
    let made_at = Rc::new(Cell::new(None));
    let shells = Shells {
        fills: Fills::TestCards,
        made_at: Rc::clone(&made_at),
    };
    let default = config.window.size;
    let _default_window = Router::new(start(config, default, shells, Wanted::default())?, handed);
    let held: GridSize = made_at
        .get()
        .ok_or("no shell was made for the first pane")?;
    let cell = handed.text.cell(TERMINAL_FONT.size);
    let more_columns = f32::from(wanted.columns) - f32::from(held.columns);
    let more_rows = f32::from(wanted.rows) - f32::from(held.rows);
    Ok(Size::new(
        more_columns.mul_add(cell.width, default.width),
        more_rows.mul_add(cell.height, default.height),
    ))
}

fn steps_of(scene: &str, cell_height: f32) -> Result<Vec<Step>, Box<dyn Error>> {
    if let Some(scene) = header_scene(scene) {
        return Ok(headers::steps(scene, cell_height));
    }
    if let Some(scene) = one_of(&menus::SCENES, scene) {
        return Ok(menus::steps(scene));
    }
    if rows::SCENES.contains(&scene) {
        return Ok(rows::steps(scene));
    }
    let mut scenes = scenes();
    scenes.extend(headers::SCENES.map(|name| (name, vec![])));
    scenes.extend(menus::SCENES.map(|name| (name, vec![])));
    scenes.extend(rows::SCENES.map(|name| (name, vec![])));
    scenes.extend(SCENES_WITH_NO_STEP.map(|name| (name, vec![])));
    let known: Vec<&str> = scenes.iter().map(|&(name, _)| name).collect();
    scenes
        .into_iter()
        .find(|&(name, _)| name == scene)
        .map(|(_, steps)| steps)
        .ok_or_else(|| {
            format!(
                "no scene called \"{scene}\" (there are: {})",
                known.join(", ")
            )
            .into()
        })
}

#[expect(
    clippy::print_stderr,
    reason = "a command-line tool reports on the terminal it was run from"
)]
fn say(message: &str) {
    eprintln!("{message}");
}
