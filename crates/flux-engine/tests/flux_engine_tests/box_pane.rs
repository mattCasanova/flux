// A pane with a box, over a shell whose marks the test writes by hand.

use std::rc::Rc;
use std::time::{Duration, Instant};

use flux_config::Config;
use flux_drawlist::{CellGrid, CellText, Fill, Item};
use flux_engine::{News, Router, StateStart};
use flux_input::{Input, KeyInput, Modifiers, NamedKey};
use flux_keys::Keymap;
use flux_mux::PaneId;
use flux_shell::hand_back_bytes;
use flux_testscene::{CELL, named, typed};

use crate::drive::{WINDOW, every_pane, handed, start_with};
use crate::fakes::{Board, Desk, DeskShells, Keeper};
use crate::headers::{mark_saying, nonce};

pub(crate) const ASKS_AFTER: Duration = Duration::from_millis(50);
pub(crate) const DIMS_AFTER: Duration = Duration::from_millis(150);

pub(crate) struct Pane {
    pub(crate) router: Router,
    pub(crate) desk: Rc<Desk>,
    pub(crate) board: Rc<Board>,
    pub(crate) keeper: Rc<Keeper>,
    pub(crate) id: PaneId,
    pub(crate) now: Instant,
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

pub(crate) fn text_of(line: &CellGrid) -> String {
    let cells = line.rows.iter().flat_map(|row| &row.cells);
    let mut text = String::new();
    for cell in cells {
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

impl Pane {
    pub(crate) fn new() -> Self {
        let (shells, desk) = DeskShells::signed(Some(nonce()));
        let board = Board::empty();
        let keeper = Rc::<Keeper>::default();
        let sidebar = Config::default().sidebar;
        let start = StateStart {
            clipboard: board.stand_in(),
            history: keeper.stand_in(),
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
            id,
            now,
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

    // The box's line, as the last pane on screen draws it.
    pub(crate) fn line(&self) -> Option<CellGrid> {
        self.lines().pop()
    }

    // Of each pane that has a box, left to right.
    pub(crate) fn lines(&self) -> Vec<CellGrid> {
        let list = self.router.draw_list(handed(self.now));
        list.clipped()
            .filter_map(|(item, clip)| match item {
                Item::CellGrid(grid) => clip
                    .filter(|clip| clip.size.height <= CELL.height)
                    .map(|_| grid.clone()),
                Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } => None,
            })
            .collect()
    }

    pub(crate) fn text(&self) -> String {
        text_of(&self.line().expect("a box"))
    }

    // The column it is in. None is none.
    pub(crate) fn caret(&self) -> Option<u16> {
        let fills = self.line().map_or_default(|line| line.fills);
        fills.first().map(|fill: &Fill| fill.columns.start)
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
