// A pane with a box, over a shell whose marks the test writes by hand.

use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_config::{Config, Footer};
use flux_drawlist::{CellGrid, CellRow, CellText, DrawList, Fill, Icon, Item};
use flux_engine::{News, Router, StateStart};
use flux_font::Face;
use flux_input::{Input, KeyInput, Modifiers, NamedKey};
use flux_keys::{Action, KeySpec, Keymap};
use flux_math::{Rect, Size};
use flux_mux::PaneId;
use flux_shell::LineKeys;
use flux_testscene::{CELL, named, typed};

use crate::drive::{WINDOW, every_pane, handed, places, start_with};
use crate::fakes::hand_back_bytes;
use crate::fakes::{Board, Desk, DeskShells, Disk, Keeper, Lookups, Wanted};
use crate::headers::{mark_saying, nonce};

pub(crate) const ASKS_AFTER: Duration = Duration::from_millis(50);
pub(crate) const DIMS_AFTER: Duration = Duration::from_millis(150);

// Room, and the line at its foot.
const UNDER_ITS_ROWS: f32 = 9.0;
// How tall the strip at the window's foot is.
const STRIP: f32 = 46.0;
// The mark's columns.
pub(crate) const BEFORE_ITS_TEXT: f32 = 2.0 * CELL.width;

// What is drawn there is the mark before a box's text.
pub(crate) fn is_a_mark(clip: Rect) -> bool {
    (clip.size.width - BEFORE_ITS_TEXT).abs() < 0.01
}

pub(crate) struct Pane {
    pub(crate) router: Router,
    pub(crate) desk: Rc<Desk>,
    pub(crate) board: Rc<Board>,
    pub(crate) keeper: Rc<Keeper>,
    pub(crate) wanted: Rc<Wanted>,
    pub(crate) lookups: Rc<Lookups>,
    // What the disk is asked for the colors of a line.
    pub(crate) looked_at: Rc<Disk>,
    pub(crate) id: PaneId,
    pub(crate) now: Instant,
    window: Size,
    // How much of the window's foot the strip has.
    strip: f32,
}

pub(crate) fn mark(before: &str) -> String {
    mark_saying(before, "")
}

pub(crate) fn opens() -> String {
    [mark("A"), mark("B")].concat()
}

pub(crate) fn runs() -> String {
    ["\r\n", &mark("C")].concat()
}

// The same of a command whose line the shell says, as a mark has it.
pub(crate) fn runs_line(escaped: &str) -> String {
    ["\r\n", &mark_saying("C", &format!("line={escaped};"))].concat()
}

pub(crate) fn ends() -> String {
    [mark("D;0"), opens()].concat()
}

pub(crate) fn replies(to: u32, last_taken: Option<u32>, said: &str) -> String {
    let last = last_taken.map_or_default(|number| number.to_string());
    mark_saying("R", &format!("to={to};last={last};{said};"))
}

pub(crate) fn takes(number: u32) -> String {
    replies(number, Some(number), "taken")
}

// As one that a job's words landed in the middle of.
pub(crate) fn broken(reply: &str) -> String {
    reply.replace("last=", "la a job is done st=")
}

// Ctrl+C is "\x03" typed.
fn as_the_system_says_it(key: KeyInput, held: Modifiers) -> KeyInput {
    let letter = key.text.as_deref().and_then(|text| text.bytes().next());
    match letter.filter(|_| held.control) {
        Some(letter) => KeyInput {
            text: Some(char::from(letter & 0x1f).to_string()),
            ..key
        },
        None => key,
    }
}

pub(crate) const fn ctrl() -> Modifiers {
    Modifiers {
        shift: false,
        control: true,
        alt: false,
        super_key: false,
    }
}

// The one thing with an outline, but for a tooltip, which has no corners so
// round.
pub(crate) fn menu_card(list: &DrawList) -> Option<Rect> {
    let mut shaped = list.shaped();
    shaped.find_map(|(rect, radius, outline)| outline.filter(|_| radius > 9.0).map(|_| rect))
}

fn text_of_row(row: &CellRow) -> String {
    let mut text = String::new();
    for cell in &row.cells {
        while text.chars().count() < usize::from(cell.column) {
            text.push(' ');
        }
        match &cell.text {
            CellText::Char(character) => text.push(*character),
            CellText::Cluster(cluster) => text.push_str(cluster),
        }
    }
    text
}

// A box's rows, with a line's end between two of them.
pub(crate) fn text_of(drawn: &CellGrid) -> String {
    let mut rows: Vec<String> = Vec::new();
    for row in &drawn.rows {
        rows.resize(row.row.into(), String::new());
        rows.push(text_of_row(row));
    }
    rows.join("\n")
}

impl Pane {
    pub(crate) fn new() -> Self {
        Self::started(Footer {
            show: false,
            muted: false,
        })
    }

    // One whose shell says it takes a line by these keys, and no prompt
    // open yet.
    pub(crate) fn whose_shell_takes(keys: LineKeys) -> Self {
        Self::made(
            Footer {
                show: false,
                muted: false,
            },
            Some(keys),
        )
    }

    // With the strip at the window's foot, or without.
    pub(crate) fn started(footer: Footer) -> Self {
        Self::made(footer, None)
    }

    fn made(footer: Footer, keys: Option<LineKeys>) -> Self {
        let (shells, desk) = DeskShells::signed(Some(nonce()));
        if let Some(keys) = keys {
            desk.takes_a_line_by(keys);
        }
        let board = Board::empty();
        let keeper = Rc::<Keeper>::default();
        let wanted = Rc::<Wanted>::default();
        let looked_at = Rc::<Disk>::default();
        let lookups = Rc::<Lookups>::default();
        let sidebar = Config::default().sidebar;
        let start = StateStart {
            footer,
            branches: lookups.stand_in(),
            clipboard: board.stand_in(),
            history: keeper.stand_in(),
            completions: wanted.stand_in(),
            paths: looked_at.stand_in(),
            ..start_with(WINDOW, Keymap::defaults(), sidebar, Box::new(shells))
        };
        let now = Instant::now();
        let router = Router::new(start, handed(now));
        let id = every_pane(&router)[0];
        Self {
            router,
            desk,
            board,
            keeper,
            wanted,
            lookups,
            looked_at,
            id,
            now,
            window: WINDOW.size,
            strip: if footer.show { STRIP } else { 0.0 },
        }
    }

    // At its first prompt, with nothing on the shell's line: the ask is the
    // first thing sent.
    pub(crate) fn at_a_prompt() -> Self {
        let mut pane = Self::new();
        pane.writes(&opens());
        pane.passes(ASKS_AFTER);
        assert_eq!(pane.sent(), [hand_back_bytes(1, None)]);
        pane.writes(&replies(1, None, "line="));
        pane
    }

    pub(crate) fn writes(&mut self, bytes: &str) {
        self.desk.feed(self.id, bytes.as_bytes());
        let _drawn = self.router.hear(News::Shell(self.id), handed(self.now));
    }

    pub(crate) fn passes(&mut self, time: Duration) -> bool {
        self.now += time;
        self.router.tick(self.now)
    }

    pub(crate) fn gives(&mut self, input: Input) -> bool {
        self.router.input(input, handed(self.now))
    }

    pub(crate) fn presses(&mut self, key: KeyInput, held: Modifiers) -> bool {
        self.gives(Input::Modifiers(held));
        let drawn = self.gives(Input::Key(as_the_system_says_it(key, held)));
        self.gives(Input::Modifiers(Modifiers::default()));
        drawn
    }

    pub(crate) fn presses_action(&mut self, action: Action) -> bool {
        let chord = crate::drive::chord_of(action);
        let key = match chord.key {
            KeySpec::Char(letter) => typed(&letter.to_string()),
            KeySpec::Named(named_key) => named(named_key),
        };
        self.presses(key, chord.modifiers)
    }

    pub(crate) fn types(&mut self, text: &str) {
        for character in text.chars() {
            self.presses(typed(&character.to_string()), Modifiers::default());
        }
    }

    pub(crate) fn enters(&mut self) -> bool {
        self.presses(named(NamedKey::Enter), Modifiers::default())
    }

    pub(crate) fn sent(&self) -> Vec<Vec<u8>> {
        self.desk
            .sent()
            .into_iter()
            .map(|(_, bytes)| bytes)
            .collect()
    }

    // The box's rows, as the last pane on screen draws them.
    pub(crate) fn line(&self) -> Option<CellGrid> {
        self.lines().pop()
    }

    // Of each pane that has a box, left to right.
    pub(crate) fn lines(&self) -> Vec<CellGrid> {
        self.boxes().into_iter().map(|(rows, _)| rows).collect()
    }

    // The rows of each's text, and where they are: over the line at its foot.
    pub(crate) fn boxes(&self) -> Vec<(CellGrid, Rect)> {
        let over_the_strip = Size::new(self.window.width, self.window.height - self.strip);
        let feet: Vec<f32> = places(&self.router, over_the_strip)
            .iter()
            .map(|(_, place)| place.bottom() - UNDER_ITS_ROWS)
            .collect();
        let is_a_foot = |at: f32| feet.iter().any(|foot| (foot - at).abs() < 0.01);
        let list = self.router.draw_list(handed(self.now));
        list.clipped()
            .filter_map(|(item, clip)| match item {
                Item::CellGrid(grid) => clip
                    .filter(|clip| is_a_foot(clip.bottom()) && !is_a_mark(*clip))
                    .map(|clip| (grid.clone(), clip)),
                Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
            })
            .collect()
    }

    // How many rows of its text the box has room for.
    pub(crate) fn box_rows(&self) -> usize {
        let (_, place) = self.boxes().pop().expect("a box");
        CELL.fit(place.size).rows.into()
    }

    pub(crate) fn resizes(&mut self, size: Size) {
        self.window = size;
        self.router.resize(size, handed(self.now));
    }

    pub(crate) fn text(&self) -> String {
        text_of(&self.line().expect("a box"))
    }

    // The column it is in. None is none.
    pub(crate) fn caret(&self) -> Option<u16> {
        self.caret_at().map(|(column, _)| column)
    }

    // And its row.
    pub(crate) fn caret_at(&self) -> Option<(u16, u16)> {
        let fills = self.line().map_or_default(|line| line.fills);
        fills
            .first()
            .map(|fill: &Fill| (fill.columns.start, fill.row))
    }

    // What each row of the menu that is open says, top first, the chosen one
    // with a star; and the line under them. None where none is open.
    pub(crate) fn menu(&self) -> Option<Vec<String>> {
        let card = self.menu_card()?;
        let list = self.router.draw_list(handed(self.now));
        let chosen = self.router.theme().ui.popup_selected_bg;
        let is_card = |item: &Item| matches!(item, Item::Rect { rect, .. } if *rect == card);
        let mut rows: Vec<String> = Vec::new();
        for item in list.items().iter().skip_while(|item| !is_card(item)) {
            match item {
                Item::Rect { color, .. } if *color == chosen => rows.push("*".to_owned()),
                // The magnifier of a search line is no row's.
                Item::Icon { icon, .. } if *icon == Icon::Search => {}
                Item::Icon { .. } => match rows.last() {
                    Some(star) if star == "*" => {}
                    _ => rows.push(String::new()),
                },
                Item::Text(text) if text.content.contains(" of ") => {
                    rows.push(text.content.clone());
                }
                // What it is goes unsaid here.
                Item::Text(text) if text.font.face == Face::Mono => {
                    if let Some(row) = rows.last_mut() {
                        row.push_str(&text.content);
                    }
                }
                Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::CellGrid(_) => {}
            }
        }
        Some(rows)
    }

    // What is said in it that is no name: a title, when each ran, its keys.
    pub(crate) fn menu_says(&self) -> Vec<String> {
        let card = self.menu_card().expect("a menu is open");
        let list = self.router.draw_list(handed(self.now));
        let is_card = |item: &Item| matches!(item, Item::Rect { rect, .. } if *rect == card);
        let its_own = list.items().iter().skip_while(|item| !is_card(item));
        its_own
            .filter_map(|item| match item {
                Item::Text(text) if text.font.face != Face::Mono => Some(text.content.clone()),
                Item::Text(_)
                | Item::Rect { .. }
                | Item::Shadow { .. }
                | Item::Icon { .. }
                | Item::CellGrid(_) => None,
            })
            .collect()
    }

    pub(crate) fn menu_card(&self) -> Option<Rect> {
        menu_card(&self.router.draw_list(handed(self.now)))
    }

    pub(crate) fn is_dim(&self) -> bool {
        let dim = self.router.theme().ui.input_dim;
        let line = self.line().expect("a box");
        let folders_and_text = line.rows.iter().flat_map(|row| &row.cells);
        folders_and_text
            .into_iter()
            .any(|cell| cell.color.to_rgb() == dim.to_rgb())
    }
}
