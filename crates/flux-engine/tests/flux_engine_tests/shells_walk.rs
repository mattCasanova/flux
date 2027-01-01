use std::collections::{HashMap, HashSet};
use std::mem;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_blocks::{BlockId, BranchTold, Changed, ChangesTold, Scrollback};
use flux_clipboard::Held;
use flux_color::Color;
use flux_complete::Look;
use flux_config::{Config, FileError, WriteError};
use flux_drawlist::{DrawList, Item};
use flux_engine::{
    BranchRead, ChangesRead, ColorAsked, Colored, CompletionAsked, DetailFound, Handed, News,
    NotSaved, PathsFound, Router, SettingsRead, TabsNews, WindowShape,
};
use flux_font::{CellSize, Families};
use flux_history::Entry;
use flux_input::{Button, Composed, Composing, Dropped, Input, Modifiers, NamedKey, Press, Wheel};
use flux_keys::Action;
use flux_lookup::Found;
use flux_math::{
    PaneHeights, PixelSize, Point, Rect, RowPart, RowsTall, Scale, Size, TerminalSize,
};
use flux_mux::{Pane, PaneId, Tab};
use flux_testscene::{CELL, CELL_PIXELS, WithCell, WithPixels, named, typed};
use flux_theme::{Slot, Themes};
use flux_views::Dot;

use crate::box_pane::menu_card;
use crate::completion::answer;
use crate::dice::Dice;
use crate::drive::{
    Around, DATE, LEFT_PRESS, LEFT_RELEASE, ON_THE_SEARCH, WINDOW, chord_of, every_pane, holds,
    in_full, key_of, noting_around, panes_room,
};
use crate::fakes::{Board, Disk, Keeper, ShellsRecord, Wanted, is_a_submit, is_an_ask};
use crate::tab_rows::rows_drawn;

const STEPS: usize = 2_500;
// How often a shell goes to another folder, whatever the dice, and every
// other time with news of it at once: else another take finds it.
const TO_A_FOLDER_EVERY: usize = 25;
const FOLDERS: [&str; 5] = ["/a", "/a/b", "/", "/c", "/d d"];
// How often a shell starts a command, or ends the one it runs, whatever
// the dice: with news of it at once every other time, as of a folder.
const A_COMMAND_EVERY: usize = 5;
const AN_ENTER_EVERY: usize = 20;
// How often a line's end is typed in the box of the pane in focus, where it
// has the keys: no part of the last, or each would be handed on at once.
const A_LINES_END_EVERY: usize = 7;
// How often the box of the pane in focus, where it has the keys, is walked
// back through the history and forward again, whatever the dice.
const A_LOOK_BACK_EVERY: usize = 10;
// How often a word is typed in the box of the pane in focus, where it has the
// keys, and a Tab after it: a third of them are answered at once, a third
// later, whatever the walk has done by then, and a third never.
const A_TAB_EVERY: usize = 9;
const COMMANDS: [&str; 3] = ["ls", "vi", "make"];
const DOTS: [Dot; 3] = [Dot::Finished, Dot::Running, Dot::Failed];
const EXIT_CODES: [i32; 4] = [0, 1, 0, 130];
// How long after the last each step of a walk comes, in turn: a rail
// takes 170 milliseconds to open, so most steps find one on its way
// where the pointer has just come onto it or left it. None is as
// short as makes two presses one (`SAME_PRESS`).
const PASSES: [Duration; 4] = [
    Duration::from_millis(40),
    Duration::from_millis(90),
    Duration::from_millis(40),
    Duration::from_secs(1),
];
// A screen the window can be on: the terminal's cell there, in
// points and in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    cell: CellSize,
    pixels: PixelSize,
}

const PLAIN: Screen = Screen {
    cell: CELL,
    pixels: CELL_PIXELS,
};
// The plain screen's twin: a Retina screen where the cell is the
// made-up one's points. Moved between the two, a pane holds the same
// cells, and only their pixels are new.
const TWIN: Screen = Screen {
    cell: CELL,
    pixels: PixelSize {
        width: 16,
        height: 32,
    },
};
// A walk is moved to the plain screen and on to its twin this often,
// whatever the dice. By the dice alone it is one move in sixteen of
// those to a new screen, and how often a walk made it turned on its
// seed: from 4 times to 19 in 2,500 steps.
const TO_THE_TWIN_EVERY: usize = 100;
// The made-up plain screen, a Retina screen's Menlo, one at scale
// 1.5, and the plain screen's twin.
const SCREENS: [Screen; 4] = [
    PLAIN,
    Screen {
        cell: CellSize {
            width: 8.5,
            height: 17.0,
        },
        pixels: PixelSize {
            width: 17,
            height: 34,
        },
    },
    Screen {
        cell: CellSize {
            width: 26.0 / 3.0,
            height: 50.0 / 3.0,
        },
        pixels: PixelSize {
            width: 13,
            height: 25,
        },
    },
    TWIN,
];
// Every action but Quit, which ends a walk: those that open and
// close panes more often than the rest.
const ACTIONS: [Action; 18] = [
    Action::NewTab,
    Action::SplitRight,
    Action::SplitRight,
    Action::SplitDown,
    Action::SplitDown,
    Action::ClosePane,
    Action::ClosePane,
    Action::CloseTab,
    Action::NextTab,
    Action::PrevTab,
    Action::FocusPaneLeft,
    Action::FocusPaneRight,
    Action::FocusPaneUp,
    Action::FocusPaneDown,
    Action::ToggleSidebar,
    Action::SidebarRail,
    Action::NewTab,
    Action::Paste,
];
// What lies over the window, now and then: the list of themes opens, the
// palette takes its place, the sheet takes the palette's, and closes. Nothing is open after them, so the rest of
// the walk's keys go where they did.
const OVER: [Action; 4] = [
    Action::PickTheme,
    Action::CommandPalette,
    Action::ShowShortcuts,
    Action::ShowShortcuts,
];
const OVER_EVERY: usize = 37;
// The strip at the window's foot comes and goes, and every pane in front
// is another height each time. Not by the dice, so the rest of the walk
// goes as it did before there was a key for it.
const FOOT: [Action; 1] = [Action::ToggleFooter];
const FOOT_EVERY: usize = 47;
// Those of a line being typed, all of them now and then.
const EDITS: [Action; 4] = [Action::Copy, Action::Cut, Action::Undo, Action::Redo];
const EDITS_EVERY: usize = 23;
// Those that scroll the pane in focus, all four now and then: up first, so
// there is somewhere to come down from.
const SCROLLS: [Action; 4] = [
    Action::ScrollPageUp,
    Action::ScrollLineUp,
    Action::ScrollLineDown,
    Action::ScrollPageDown,
];
const SCROLLS_EVERY: usize = 29;
// Those that work on a block of the pane in focus, and the clear that takes
// its blocks away, all of them now and then.
const BLOCKS: [Action; 5] = [
    Action::PrevBlock,
    Action::NextBlock,
    Action::CopyBlockOutput,
    Action::RerunBlock,
    Action::ClearPane,
];
const BLOCKS_EVERY: usize = 41;
// Those a digit runs, one of them now and then, each in its turn, and
// then back to the tab that was in front: a tab that comes in front is a
// tab looked at, and all of them at once would leave no tab's dot for the
// walk to see. Back, so the rest of the walk goes as it did before there
// were keys for these.
const TO_A_TAB: [Action; 9] = [
    Action::Tab1,
    Action::Tab2,
    Action::Tab3,
    Action::Tab4,
    Action::Tab5,
    Action::Tab6,
    Action::Tab7,
    Action::Tab8,
    Action::LastTab,
];
// Not oftener: seed 2 shows a failed tab's dot in 66 steps, six over the
// least the walk asks for, and a jump at the wrong step looks at that tab.
const TO_A_TAB_EVERY: usize = 71;
// How many of them are a tab's number: the last goes to the last tab.
const NUMBERED: usize = 8;
// The settings page is opened and closed again now and then, and not by the
// dice: its pane has no shell, which every check after a step would take
// for a pane left without one.
const SETTINGS_EVERY: usize = 61;
// One pane hides the others of its tab now and then, and the walk goes on
// so: a split, a move of the focus, the zoomed pane's end or this key again
// brings them back. Not by the dice, so the rest of the walk goes as it did
// before there was a key for it.
const ZOOM: [Action; 1] = [Action::ZoomPane];
// At 53 and at 73 the key lands where seed 2 was about to look at a failed
// tab, and its dot is drawn in 59 steps, one under the least. Here it is
// drawn in 67, as it was before there was this key.
const ZOOM_EVERY: usize = 83;
// The keys of the terminal's text, all three now and then: the last puts
// the size back.
const TEXT_SIZE: [Action; 3] = [Action::FontBigger, Action::FontSmaller, Action::FontReset];
const TEXT_SIZE_EVERY: usize = 59;
// What a walk's clipboard holds. Every shell of a walk is a test
// card, whose program asks for no marks round a paste: a pane is
// sent this with a return for its line break, and the search field
// takes it less its line break.
const PASTED: &str = "pasted\n";
const PASTED_TO_A_PANE: &[u8] = b"pasted\r";
const PASTED_IN_THE_FIELD: usize = 6;
// A file is dropped on the window now and then, and not by the dice, so
// the rest of the walk goes as it did before a file could be. A pane's
// program is sent its path as a word, with a space after it.
const DROPPED: &str = "/tmp/dropped";
const DROPPED_TO_A_PANE: &[u8] = b"/tmp/dropped ";
const A_DROP_EVERY: usize = 43;
// No chord has one of these, whatever modifiers are held, so none
// closes the last pane behind the walk's back.
const TYPED: [&str; 4] = ["a", "x", "é", " "];
const NAMED: [NamedKey; 4] = [
    NamedKey::Escape,
    NamedKey::Backspace,
    NamedKey::ArrowLeft,
    NamedKey::Enter,
];
const BUTTONS: [Button; 3] = [Button::Left, Button::Right, Button::Middle];
// `Router`'s public methods that take `&mut self`, `new` aside.
// One added there is added here and to `Walk`. The compiler holds
// that one which changes the tabs or the layout ends by keeping the
// panes; only this walk checks that the keep then leaves every shell
// right, whatever the call was.
const METHODS: [&str; 9] = [
    "resize",
    "input",
    "pick",
    "hear",
    "run",
    "tick",
    "cell_changed",
    "asked_to_save",
    "asked_of_the_themes",
];
const INPUT_KINDS: usize = 15;
const NEWS_KINDS: usize = 14;
// A walk types to its shells, keys and text an input method made,
// each counted by the kind of input that sent it: fewer than it
// presses, as the search field has the keys at times and Cmd is held
// at others. The three walks send 135, 143 and 145 keys, and 31,
// 46 and 30 texts.
const LEAST_KEYS_SENT: usize = 50;
const LEAST_TEXTS_SENT: usize = 20;
// A walk pastes, by each of the three ways there are to run an
// action, to whichever has the keys: a pane most often, and the
// search field at times. The three walks paste 22, 23 and 20 times
// to a pane's shell and 13, 12 and 16 times to the field.
const LEAST_PASTES_TO_A_PANE: usize = 15;
const LEAST_PASTES_TO_THE_FIELD: usize = 3;
// And to boxes, as every other shell has one. The three walks type 1038, 797
// and 1007 times to one, paste 10, 6 and 12 times, hand on 60, 41 and 50 lines,
// and ask 35, 18 and 32 shells what lies on their line.
const LEAST_TYPED_IN_BOXES: usize = 550;
const LEAST_PASTES_TO_A_BOX: usize = 4;
const LEAST_LINES_SUBMITTED: usize = 25;
const LEAST_ASKS: usize = 10;
// The three walks look back in a box 29, 23 and 29 times.
const LEAST_LOOKS_BACK: usize = 18;
// The three walks ask for a folder 37, 19 and 39 times, and are answered at
// once 12, 6 and 13 times. A menu opens 10, 6 and 12 times.
const LEAST_TABS_ASKED: usize = 15;
const LEAST_TABS_ANSWERED_AT_ONCE: usize = 4;
const LEAST_MENUS_OPENED: usize = 4;
// More than there are in a box, or in the commands run before.
const MOST_ROWS_WALKED: usize = 1_000;
// The three walks have a box of more rows than one in view after 540, 297 and
// 650 of their steps.
const LEAST_TALL_BOXES: usize = 200;
// A walk's shells end by themselves, and their ends are found both
// ways there are: at news of the shell, and with that news still on
// its way, by a take that follows a new size or a tab coming in
// front, or that a paste or the keyboard's coming or going asks
// its shell first. The three walks find 33, 45 and 29 the first way
// and 39, 32 and 40 the second.
const LEAST_ENDS_FOUND_EACH_WAY: usize = 20;
// A walk turns its wheel with the pointer anywhere, and it is over
// a pane often enough: the three walks scroll a pane 11, 17 and 11
// times.
const LEAST_WHEELS_OVER_A_PANE: usize = 10;
const LEAST_KEYS_THAT_SCROLLED: usize = 10;
// And of the panes a wheel turned, some are typed to after, or
// pasted to: the three walks put 4, 9 and 6 views at rest so.
const LEAST_VIEWS_RESTED: usize = 3;
// A shell goes to a folder 50 times with no news of it. In the three
// walks another take finds each of them within 25 steps.
const LEAST_FOLDERS_FOUND_BY_ANOTHER_TAKE: usize = 30;
// The three walks have the dot that is drawn least in a row after 157, 261
// and 164 of their steps.
const LEAST_STEPS_WITH_EACH_DOT: usize = 60;
const LEAST_FAILURES_TYPED_PAST: usize = 20;
// The three walks have a rail over the panes after 40, 44 and 24 of
// their steps.
const LEAST_RAILS_OVER_THE_PANES: usize = 20;
// What the system says once no PTY is left.
const NO_PTY: &str = "no PTY is left";

// Every kind is named, as an input's is below.
const fn news_kind(news: &News) -> &'static str {
    match news {
        News::Saved(_) => "Saved",
        News::NotSaved(_) => "NotSaved",
        News::Shell(_) => "Shell",
        News::Branch(_) => "Branch",
        News::Changes(_) => "Changes",
        News::History(_) => "History",
        News::Completion(_) => "Completion",
        News::Paths(_) => "Paths",
        News::Detail(_) => "Detail",
        News::Settings(_) => "Settings",
        News::Themes(_) => "Themes",
        News::Fonts(_) => "Fonts",
        News::Colored(_) => "Colored",
        News::Tabs(_) => "Tabs",
    }
}

// Every kind is named, so a new kind of input does not build until
// it is here, and the walk does not pass until it gives one.
const fn kind(input: &Input) -> &'static str {
    match input {
        Input::Key(_) => "Key",
        Input::Modifiers(_) => "Modifiers",
        Input::Composing(_) => "Composing",
        Input::Composed(_) => "Composed",
        Input::PointerMoved(_) => "PointerMoved",
        Input::PointerLeft => "PointerLeft",
        Input::Button { .. } => "Button",
        Input::Wheel(_) => "Wheel",
        Input::Dropped(_) => "Dropped",
        Input::FocusGained => "FocusGained",
        Input::FocusLost => "FocusLost",
        Input::Shown => "Shown",
        Input::Hidden => "Hidden",
        Input::Scale(_) => "Scale",
        Input::QuitRequested => "QuitRequested",
    }
}

fn entry(command: &str) -> Entry {
    Entry::of(command.as_bytes().to_vec(), None).expect("one that is kept")
}

// Only a store of blocks makes the name of one.
fn a_prompt() -> BlockId {
    let mut kept = Scrollback::new(1);
    kept.start_prompt(0, None);
    kept.newest_prompt().expect("just started").block
}

fn cells_tall(rows: usize, cell: f32) -> f32 {
    f32::from(u16::try_from(rows).expect("a pane's rows")) * cell
}

// Who a paste is for, as the walk works it out before the paste:
// the pane that has the keys, or none while the search field has
// them, whether its box takes it, and how many characters the field holds.
struct BeforeAPaste {
    pane: Option<PaneId>,
    in_its_box: bool,
    searched: usize,
}

// A router, with everything a walk changes that the router is handed
// and does not hold: the window's size, the cell of the screen it is
// on, in points and in pixels, and the time.
struct Walk {
    router: Router,
    shells: Rc<ShellsRecord>,
    keeper: Rc<Keeper>,
    wanted: Rc<Wanted>,
    looked_at: Rc<Disk>,
    window: Size,
    screen: Screen,
    now: Instant,
    dice: Dice,
    called: HashSet<&'static str>,
    given: HashSet<&'static str>,
    heard: HashSet<&'static str>,
    keys_sent: usize,
    texts_sent: usize,
    typed_in_boxes: usize,
    lines_submitted: usize,
    asks: usize,
    pastes_to_a_box: usize,
    looks_back: usize,
    tabs_asked: usize,
    tabs_answered_at_once: usize,
    menus_opened: usize,
    // One that is answered late.
    unanswered: Option<CompletionAsked>,
    // After how many steps a box in view had more rows than one.
    tall_boxes: usize,
    // How often the window came to a screen where the cell is the
    // same points and other pixels.
    only_new_pixels: usize,
    // How many shells first said they had ended at news of them.
    ends_found_at_news: usize,
    // Where the pointer is, as the last input of it said.
    pointer: Option<Point>,
    // How many turns of the wheel scrolled a pane.
    wheels_over_a_pane: usize,
    keys_scrolled_a_pane: usize,
    // The panes a wheel has scrolled since they were last typed to:
    // the next thing typed to one puts its view at rest.
    wheel_turned: HashSet<PaneId>,
    // How many views were put at rest for what was typed.
    rests: usize,
    // True while the key of the chord that pastes is handed in: what
    // that input sends is a paste, and no key's bytes.
    pasting: bool,
    // Whether the strip at the window's foot is asked for: the walk
    // alone asks, by the action. No shell of it takes the whole screen.
    foot: bool,
    pastes_to_a_pane: usize,
    drops_to_a_pane: usize,
    pastes_to_the_field: usize,
    folders_gone_to: usize,
    // How many of those were first said at a take no news asked for.
    folders_found_by_another_take: usize,
    commands_told_of: usize,
    // How many failed with one after them that ended well in one take.
    failures_typed_past: usize,
    // After how many steps each dot was in a row.
    dots_drawn: HashMap<Dot, usize>,
    steps: usize,
    // After how many steps a rail was open, or on its way: over the
    // panes, whose shells are told nothing of it.
    rails_over_the_panes: usize,
}

impl Walk {
    fn new(window: WindowShape, seed: u64) -> Self {
        let board = Board::holding(Held::Text(PASTED.to_owned()));
        let sidebar = Config::default().sidebar;
        let around = Around {
            board,
            ..Around::default()
        };
        let text = WithCell(PLAIN.cell);
        let (router, shells) = noting_around(window, sidebar, &text, &around);
        shells.give_boxes();
        Self {
            router,
            shells,
            keeper: around.keeper,
            wanted: around.wanted,
            looked_at: around.looked_at,
            window: window.size,
            screen: PLAIN,
            now: Instant::now(),
            dice: Dice::new(seed),
            called: HashSet::new(),
            given: HashSet::new(),
            heard: HashSet::new(),
            keys_sent: 0,
            texts_sent: 0,
            typed_in_boxes: 0,
            lines_submitted: 0,
            asks: 0,
            pastes_to_a_box: 0,
            looks_back: 0,
            tabs_asked: 0,
            tabs_answered_at_once: 0,
            menus_opened: 0,
            unanswered: None,
            tall_boxes: 0,
            only_new_pixels: 0,
            ends_found_at_news: 0,
            pointer: None,
            wheels_over_a_pane: 0,
            keys_scrolled_a_pane: 0,
            wheel_turned: HashSet::new(),
            rests: 0,
            pasting: false,
            foot: false,
            pastes_to_a_pane: 0,
            pastes_to_the_field: 0,
            drops_to_a_pane: 0,
            folders_gone_to: 0,
            folders_found_by_another_take: 0,
            commands_told_of: 0,
            failures_typed_past: 0,
            dots_drawn: HashMap::new(),
            steps: 0,
            rails_over_the_panes: 0,
        }
    }

    // Each of these is one of `Router`'s public `&mut` methods,
    // and the only place the walk calls it.

    fn input(&mut self, input: Input) {
        self.given.insert(kind(&input));
        self.called.insert("input");
        let handed = Handed {
            text: &WithCell(self.screen.cell),
            pixels: &WithPixels(self.screen.pixels),
            now: self.now,
            date: DATE,
            zoom: 1.0,
        };
        let focus = self.router.tabs().current_tab().map(Tab::focus);
        let composed = matches!(input, Input::Composed(_));
        let is_typing = matches!(input, Input::Key(_) | Input::Composed(_));
        let has_keys = focus.filter(|_| !self.router.sidebar().has_keys());
        let in_a_box = has_keys.is_some_and(|pane| self.shells.has_a_box_with_the_keys(pane));
        let wheel = matches!(input, Input::Wheel(_));
        let before = mem::take(&mut self.pasting).then(|| self.before_a_paste());
        let a_drop = matches!(input, Input::Dropped(_)).then(|| self.before_a_paste());
        match input {
            Input::PointerMoved(at) => self.pointer = Some(at),
            Input::PointerLeft => self.pointer = None,
            _ => {}
        }
        // Worked out from where the panes lie, before the input, and
        // never asked of the router.
        let under_the_pointer = if wheel {
            self.pane_under_the_pointer()
        } else {
            None
        };
        let _changed = self.router.input(input, handed);
        if let Some(before) = before {
            return self.check_the_paste(&before);
        }
        if let Some(had_the_keys) = a_drop {
            return self.check_the_drop(&had_the_keys);
        }
        // What is typed goes to the pane that had the focus, of the
        // tab in front, and to no other.
        let (sent, submits): (Vec<PaneId>, Vec<bool>) = self
            .shells
            .sent()
            .into_iter()
            .map(|(pane, bytes)| (pane, is_a_submit(&bytes)))
            .unzip();
        self.typed_in_boxes += usize::from(is_typing && in_a_box);
        for (pane, is_a_line) in sent.iter().zip(submits) {
            assert_eq!(Some(*pane), focus, "a key sent to a pane not in focus");
            assert_eq!(
                in_a_box, is_a_line,
                "a box hands on lines, and nothing else does"
            );
            if is_a_line {
                self.lines_submitted += 1;
            } else if composed {
                self.texts_sent += 1;
            } else {
                self.keys_sent += 1;
            }
        }
        self.check_the_rests(&sent);
        self.check_the_wheel(wheel, under_the_pointer, &sent);
    }

    // A pane's view is put at rest by the first thing sent it after
    // a wheel turned it, a key or a paste, and by nothing else.
    fn check_the_rests(&mut self, sent: &[PaneId]) {
        let to_rest: Vec<PaneId> = sent
            .iter()
            .copied()
            .filter(|pane| self.wheel_turned.remove(pane))
            .collect();
        assert_eq!(
            self.shells.rested(),
            to_rest,
            "a view the wheel turned is put at rest by what is typed to its pane, and by nothing else"
        );
        self.rests += to_rest.len();
    }

    // Who has the keys, and what the search field holds: worked out
    // before a paste, from what the router shows of its tabs and
    // its sidebar.
    fn before_a_paste(&self) -> BeforeAPaste {
        let sidebar = self.router.sidebar();
        let pane = if sidebar.has_keys() {
            None
        } else {
            self.router.tabs().current_tab().map(Tab::focus)
        };
        BeforeAPaste {
            pane,
            in_its_box: pane.is_some_and(|pane| self.shells.would_have_the_keys(pane)),
            searched: sidebar.search().text().chars().count(),
        }
    }

    // What was pasted went to whichever had the keys and to nothing
    // else: the pane in focus is sent it whole, in one send, and no
    // other pane anything; or the search field has it, and no pane
    // is sent a byte.
    fn check_the_paste(&mut self, before: &BeforeAPaste) {
        let sent = self.shells.sent();
        let searched = self.router.sidebar().search().text().chars().count();
        if before.in_its_box {
            assert_eq!(sent, [], "its box has it");
            assert_eq!(searched, before.searched, "and not the search field");
            self.pastes_to_a_box += 1;
            self.check_the_rests(&[]);
        } else if let Some(pane) = before.pane {
            assert_eq!(
                sent,
                [(pane, PASTED_TO_A_PANE.to_vec())],
                "a paste goes to the pane that had the keys, and to no other"
            );
            assert_eq!(searched, before.searched, "and not to the search field");
            self.pastes_to_a_pane += 1;
            self.check_the_rests(&[pane]);
        } else {
            assert_eq!(sent, [], "the search field had the keys");
            assert_eq!(searched, before.searched + PASTED_IN_THE_FIELD);
            self.pastes_to_the_field += 1;
            self.check_the_rests(&[]);
        }
    }

    // A file dropped with no place said goes where a paste would, wherever
    // the pointer is: the pane that had the keys is sent its path, in one send, and no other
    // pane anything; a box has it and sends nothing; and the search field
    // takes no file.
    fn check_the_drop(&mut self, before: &BeforeAPaste) {
        let sent = self.shells.sent();
        let searched = self.router.sidebar().search().text().chars().count();
        assert_eq!(searched, before.searched, "the search field takes no file");
        let Some(pane) = before.pane.filter(|_| !before.in_its_box) else {
            assert_eq!(sent, [], "a box has it, or the search field had the keys");
            return self.check_the_rests(&[]);
        };
        assert_eq!(
            sent,
            [(pane, DROPPED_TO_A_PANE.to_vec())],
            "a file dropped goes to the pane that had the keys, and to no other"
        );
        self.drops_to_a_pane += 1;
        self.check_the_rests(&[pane]);
    }

    // A turn of the wheel scrolls the pane under the pointer and no
    // other, whichever has the focus, and sends no shell anything:
    // every shell of a walk is on its main screen.
    fn check_the_wheel(&mut self, wheel: bool, under_the_pointer: Option<PaneId>, sent: &[PaneId]) {
        let scrolled: Vec<PaneId> = self
            .shells
            .scrolled()
            .into_iter()
            .map(|(pane, _)| pane)
            .collect();
        if !wheel {
            assert_eq!(scrolled, [], "nothing but a wheel scrolls a pane");
            return;
        }
        assert_eq!(sent, [], "a wheel sent a shell's program something");
        assert!(scrolled.len() <= 1, "one wheel scrolled {scrolled:?}");
        for pane in &scrolled {
            assert_eq!(
                Some(*pane),
                under_the_pointer,
                "a wheel scrolled a pane the pointer is not over"
            );
        }
        self.wheels_over_a_pane += scrolled.len();
        self.wheel_turned.extend(scrolled);
    }

    // Where the panes lie, worked out here: the strip at the window's
    // foot, 46 points, takes its room where 120 are left over it.
    fn room(&self) -> Rect {
        let all = panes_room(&self.router, self.window);
        let over = all.size.height - 46.0;
        if self.foot && over >= 120.0 {
            Rect::new(all.origin.x, all.origin.y, all.size.width, over)
        } else {
            all
        }
    }

    fn places(&self) -> Vec<(PaneId, Rect)> {
        let tab = self.router.tabs().current_tab();
        tab.map_or_default(|tab| tab.places(self.room()))
    }

    // The pane of the tab in front whose place the pointer is in.
    fn pane_under_the_pointer(&self) -> Option<PaneId> {
        let at = self.pointer?;
        // A menu lies over them.
        if menu_card(&self.drawn()).is_some_and(|card| card.contains(at)) {
            return None;
        }
        self.places()
            .into_iter()
            .find(|(_, place)| place.contains(at))
            .map(|(pane, _)| pane)
    }

    fn run(&mut self, action: Action) {
        self.called.insert("run");
        let handed = Handed {
            text: &WithCell(self.screen.cell),
            pixels: &WithPixels(self.screen.pixels),
            now: self.now,
            date: DATE,
            zoom: 1.0,
        };
        let before = (action == Action::Paste).then(|| self.before_a_paste());
        let focus = self.router.tabs().current_tab().map(Tab::focus);
        self.router.run(action, handed);
        if let Some(before) = before {
            self.check_the_paste(&before);
        }
        if SCROLLS.contains(&action) {
            self.check_the_scroll_key(focus);
        }
        // A step to another block may move the view, as the wheel does.
        if [Action::PrevBlock, Action::NextBlock].contains(&action) {
            self.wheel_turned.extend(focus);
        }
    }

    // A key that scrolls is a turn of the wheel over the pane in focus, and
    // over no other.
    fn check_the_scroll_key(&mut self, focus: Option<PaneId>) {
        let scrolled = self.shells.scrolled().into_iter();
        let scrolled: Vec<PaneId> = scrolled.map(|(pane, _)| pane).collect();
        assert!(scrolled.len() <= 1, "one key scrolled {scrolled:?}");
        for pane in &scrolled {
            assert_eq!(Some(*pane), focus, "a key scrolled a pane not in focus");
        }
        self.keys_scrolled_a_pane += scrolled.len();
        self.wheel_turned.extend(scrolled);
    }

    fn pick(&mut self, action: Action) {
        self.called.insert("pick");
        let handed = Handed {
            text: &WithCell(self.screen.cell),
            pixels: &WithPixels(self.screen.pixels),
            now: self.now,
            date: DATE,
            zoom: 1.0,
        };
        let before = (action == Action::Paste).then(|| self.before_a_paste());
        let _changed = self.router.pick(action, handed);
        if let Some(before) = before {
            self.check_the_paste(&before);
        }
    }

    // True when a frame was asked for.
    fn hear(&mut self, news: News) -> bool {
        self.heard.insert(news_kind(&news));
        self.called.insert("hear");
        let handed = Handed {
            text: &WithCell(self.screen.cell),
            pixels: &WithPixels(self.screen.pixels),
            now: self.now,
            date: DATE,
            zoom: 1.0,
        };
        let asked = match news {
            News::Shell(pane) if !self.shells.said_ended(pane) => Some(pane),
            News::Shell(_)
            | News::Saved(_)
            | News::NotSaved(_)
            | News::Branch(_)
            | News::Changes(_)
            | News::History(_)
            | News::Completion(_)
            | News::Paths(_)
            | News::Detail(_)
            | News::Settings(_)
            | News::Themes(_)
            | News::Fonts(_)
            | News::Colored(_)
            | News::Tabs(_) => None,
        };
        let rows = rows_drawn(&self.drawn(), self.router.theme());
        let changed = self.router.hear(news, handed);
        assert!(
            changed || rows == rows_drawn(&self.drawn(), self.router.theme()),
            "a row changed at news, and no frame was asked for"
        );
        if asked.is_some_and(|pane| self.shells.said_ended(pane)) {
            self.ends_found_at_news += 1;
        }
        changed
    }

    fn drawn(&self) -> DrawList {
        self.router.draw_list(Handed {
            text: &WithCell(self.screen.cell),
            pixels: &WithPixels(self.screen.pixels),
            now: self.now,
            date: DATE,
            zoom: 1.0,
        })
    }

    fn resize(&mut self, size: Size) {
        self.called.insert("resize");
        self.window = size;
        let handed = Handed {
            text: &WithCell(self.screen.cell),
            pixels: &WithPixels(self.screen.pixels),
            now: self.now,
            date: DATE,
            zoom: 1.0,
        };
        self.router.resize(size, handed);
    }

    fn tick(&mut self) {
        self.called.insert("tick");
        let _changed = self.router.tick(self.now);
        let sent = self.shells.sent();
        assert!(sent.iter().all(|(_, bytes)| is_an_ask(bytes)), "{sent:?}");
        self.asks += sent.len();
    }

    // The window comes to another screen, or to the one it is on.
    fn move_to(&mut self, screen: Screen) -> String {
        if screen.cell == self.screen.cell && screen.pixels != self.screen.pixels {
            self.only_new_pixels += 1;
        }
        self.screen = screen;
        // A cell is another size on a new screen, and where the settings
        // name another font: every other time it is the second.
        if self.steps.is_multiple_of(2) {
            self.cell_changed();
            return format!("another font, with the cell of {screen:?}");
        }
        self.input(Input::Scale(Scale(2.0)));
        format!("a new screen, {screen:?}")
    }

    fn cell_changed(&mut self) {
        self.called.insert("cell_changed");
        let handed = Handed {
            text: &WithCell(self.screen.cell),
            pixels: &WithPixels(self.screen.pixels),
            now: self.now,
            date: DATE,
            zoom: 1.0,
        };
        let _changed = self.router.cell_changed(handed);
    }

    fn drag(&mut self, from: Point, to: Point) {
        self.input(Input::PointerMoved(from));
        self.input(LEFT_PRESS);
        self.input(Input::PointerMoved(to));
        self.input(LEFT_RELEASE);
    }

    // In the last 36 points of the title bar is the button that takes the
    // strip at the window's foot away. The walk works the panes' room out
    // by itself, so it takes the strip away by its action alone, and a
    // press that would land there lands under it. `foot.rs` presses it.
    fn off_the_foots_button(&self, at: Point) -> Point {
        let across = self.window.width - 36.0..self.window.width;
        if at.y < 34.0 && across.contains(&at.x) {
            Point::new(at.x, 34.0)
        } else {
            at
        }
    }

    fn anywhere(&mut self) -> Point {
        Point::new(
            self.dice.between(0, 1_800) - 20.0,
            self.dice.between(0, 1_100) - 20.0,
        )
    }

    // How wide the sidebar is in what was drawn.
    fn panel_in(&self, list: &DrawList) -> f32 {
        let panel = self.router.theme().ui.tab_bg;
        list.rects()
            .find(|&(_, color)| color == panel)
            .map_or(0.0, |(rect, _)| rect.size.width)
    }

    // News of the settings file: of a write that failed, and once a walk
    // each of a file that cannot be read and a write that was made, in
    // place of the same news again, so that the dice are thrown as before.
    fn settings_news(&mut self) -> String {
        let width = vec![flux_config::rows::SIDEBAR_WIDTH.set_to(300.0)];
        if self.heard.contains("NotSaved") && !self.heard.contains("Settings") {
            let refused = "settings file: line 1 is not a setting".to_owned();
            self.hear(News::Settings(SettingsRead::Refused(refused)));
            return "news of a settings file that cannot be read".to_owned();
        }
        if self.heard.contains("Settings") && !self.heard.contains("Saved") {
            self.hear(News::Saved(width));
            return "news of a setting saved".to_owned();
        }
        if self.heard.contains("Saved") && !self.heard.contains("Themes") {
            self.hear(News::Themes(Themes::built_in().listed().into()));
            return "news of the themes there are".to_owned();
        }
        if self.heard.contains("Themes") && !self.heard.contains("Fonts") {
            self.hear(News::Fonts(Arc::new(Families {
                every: vec!["Helvetica".to_owned(), "Menlo".to_owned()],
                monospace: vec!["Menlo".to_owned()],
            })));
            return "news of the fonts installed".to_owned();
        }
        if self.heard.contains("Fonts") && !self.heard.contains("Colored") {
            self.hear(News::Colored(Colored {
                asked: ColorAsked {
                    theme: None,
                    slot: Slot::BACKGROUND,
                    color: Color::WHITE,
                },
                result: Err("there is no themes folder to keep a theme in".to_owned()),
            }));
            return "news of a color that was not set".to_owned();
        }
        if self.heard.contains("Colored") && !self.heard.contains("Tabs") {
            self.hear(News::Tabs(TabsNews::NotSaved));
            return "news of tabs that were not saved".to_owned();
        }
        self.hear(News::NotSaved(NotSaved {
            changes: width,
            cause: WriteError::Unread(FileError::NotAFile),
        }));
        "news of a setting not saved".to_owned()
    }

    // One thing that can happen to Flux, picked by the dice, some
    // time after the last. What it was, for a failure to name.
    fn step(&mut self) -> String {
        self.now += PASSES[self.steps % PASSES.len()];
        self.steps += 1;
        match self.dice.below(25) {
            0..=7 => self.act(),
            8 => {
                let size = Size::new(self.dice.between(0, 1_800), self.dice.between(0, 1_100));
                self.resize(size);
                format!("a resize to {size:?}")
            }
            9 => {
                let screen = self.dice.one_of(&SCREENS);
                self.move_to(screen)
            }
            10 | 11 => self.drag_something(),
            12 => self.point(),
            13 => self.click(),
            14 => self.type_something(),
            15 => self.compose(),
            16 => self.come_and_go(),
            17 => self.settings_news(),
            18 => {
                self.tick();
                "a tick".to_owned()
            }
            19 => self.shell_news(),
            20 => {
                self.shells.fail(NO_PTY);
                "no shell can be started from now on".to_owned()
            }
            21 | 22 => {
                self.shells.start_again();
                "a shell can be started again".to_owned()
            }
            23 => self.a_shell_ends(),
            _ => {
                let held = Modifiers {
                    shift: self.dice.heads(),
                    control: self.dice.heads(),
                    alt: self.dice.heads(),
                    super_key: self.dice.heads(),
                };
                self.input(Input::Modifiers(held));
                format!("{held:?} held")
            }
        }
    }

    // The panes whose shell has not ended. One whose shell has, and
    // nobody has asked it since, is open yet.
    fn running(&self) -> Vec<PaneId> {
        every_pane(&self.router)
            .into_iter()
            .filter(|pane| !self.shells.has_ended(*pane))
            .collect()
    }

    // A shell ends by itself, as when `exit` is typed. As often as
    // not the news of it comes at once, as a shell's wake brings it.
    // Else it is still on its way, and the end is found by whatever
    // asks the shell first: a new size, its tab coming in front, or
    // news of it at some later step. The last running shell is left
    // alone: its end quits, which is the walk's end and not a step
    // of it.
    fn a_shell_ends(&mut self) -> String {
        let running = self.running();
        if running.len() < 2 {
            return "no shell to spare".to_owned();
        }
        let pane = self.dice.one_of(&running);
        self.shells.end(pane);
        if self.dice.heads() {
            self.hear(News::Shell(pane));
            return format!("the shell of {pane:?} ended, with news of it");
        }
        format!("the shell of {pane:?} ended, its news on its way")
    }

    // Not by the dice, so the rest of a walk is as it was without it. A
    // shell that has ended says no more. True where the news of it is
    // still on its way.
    fn a_shell_goes_to_a_folder(&mut self) -> Option<(PaneId, &'static str)> {
        let running = self.running();
        let pane = running[self.folders_gone_to % running.len()];
        let folder = FOLDERS[self.folders_gone_to % FOLDERS.len()];
        self.folders_gone_to += 1;
        self.shells.go(pane, folder);
        // Of a prompt its card never had: it changes nothing.
        self.hear(News::Branch(BranchRead {
            pane,
            told: BranchTold {
                prompt: a_prompt(),
                folder: folder.as_bytes().to_vec().into(),
                branch: None,
            },
        }));
        // Of a folder its shell has not said yet, or is in: the strip may
        // say it.
        self.hear(News::Changes(ChangesRead {
            pane,
            told: ChangesTold {
                prompt: a_prompt(),
                folder: folder.as_bytes().to_vec().into(),
                changes: Some(Changed {
                    files: self.folders_gone_to,
                    ..Changed::default()
                }),
            },
        }));
        if self.folders_gone_to.is_multiple_of(2) {
            self.hear(News::Shell(pane));
            assert_eq!(self.shells.said_folder(pane), Some(folder));
            return None;
        }
        Some((pane, folder))
    }

    // Not by the dice either: they hold a modifier too often. Where a box has
    // the keys its line is handed on.
    fn an_enter(&mut self) {
        self.input(Input::Modifiers(Modifiers::default()));
        self.input(Input::Key(named(NamedKey::Enter)));
    }

    // Nor this.
    fn a_lines_end(&mut self) {
        self.input(Input::Modifiers(Modifiers::default()));
        if self.in_a_box().is_none() {
            return;
        }
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        self.input(Input::Modifiers(shift));
        self.input(Input::Key(named(NamedKey::Enter)));
        self.input(Input::Modifiers(Modifiers::default()));
    }

    // The pane in focus, where its box has the keys.
    fn in_a_box(&self) -> Option<PaneId> {
        let focus = self.router.tabs().current_tab().map(Tab::focus);
        focus
            .filter(|_| !self.router.sidebar().has_keys())
            .filter(|pane| self.shells.has_a_box_with_the_keys(*pane))
    }

    // Not by the dice either. What the box then holds and draws is as it was,
    // and its shell is sent nothing. The files are asked for once a walk.
    fn a_look_back(&mut self) {
        self.input(Input::Modifiers(Modifiers::default()));
        // A key that makes the box taller or lower takes what its shell has,
        // and that is to change nothing here: so it is taken before.
        if let Some(pane) = self.in_a_box() {
            self.hear(News::Shell(pane));
        }
        if self.in_a_box().is_none() {
            return;
        }
        // Up is a menu's while one is open.
        self.input(Input::Key(named(NamedKey::Escape)));
        let told = Found::New(vec![entry("elsewhere"), entry("too")]);
        self.hear(News::History(told));
        let _as_the_window_gained_the_keyboard = self.keeper.reads();
        // Up over the rows of what is typed there, until a walk begins, and
        // out of it to where it began.
        let mut ups = 0;
        while self.keeper.reads() == 0 {
            assert!(ups < MOST_ROWS_WALKED, "no walk ever begins");
            self.input(Input::Key(named(NamedKey::ArrowUp)));
            ups += 1;
        }
        self.input(Input::Key(named(NamedKey::Escape)));
        let before = self.drawn();
        for _ in 0..2_u8 {
            self.input(Input::Key(named(NamedKey::ArrowUp)));
        }
        assert_eq!(self.keeper.reads(), 1);
        // A command is of more rows than one in a pane of a few columns.
        let mut downs = 0;
        while self.drawn() != before {
            assert!(downs < MOST_ROWS_WALKED, "never back at what was typed");
            self.input(Input::Key(named(NamedKey::ArrowDown)));
            downs += 1;
        }
        assert_eq!(self.keeper.reads(), 0, "once a walk");
        self.looks_back += 1;
    }

    // Not by the dice either. No shell hears of any of it. Each name is
    // another, so that what was found for one Tab is not what the next wants.
    fn a_tab(&mut self) {
        self.input(Input::Modifiers(Modifiers::default()));
        if let Some(late) = self.unanswered.take() {
            self.hear(answer(&late, &["f-late"]));
        }
        let Some(pane) = self.in_a_box() else {
            return;
        };
        // Every other one by a whole path, as few shells have said a folder.
        let start = format!("f{}-", self.tabs_asked);
        let is_whole = self.tabs_asked.is_multiple_of(2);
        let root = if is_whole { "/" } else { "" };
        // An undo may have left the caret before some of the text.
        self.input(Input::Key(named(NamedKey::End)));
        for character in format!("ls {root}{start}").chars() {
            self.input(Input::Key(typed(&character.to_string())));
        }
        if let Some(asked) = self.looked_at.asked().pop() {
            let there = vec![is_whole; asked.paths.len()];
            self.hear(News::Paths(PathsFound { asked, there }));
        }
        // Typing lets go of what is selected of the output, with a take that may
        // learn that a command runs.
        if self.in_a_box() != Some(pane) {
            return;
        }
        self.input(Input::Key(named(NamedKey::Tab)));
        self.input(Input::Key(named(NamedKey::Tab)));
        let mut asked = self.wanted.asked();
        let said = self.shells.said_folder(pane);
        let folder = if is_whole { Some("/") } else { said };
        let look = folder.map(|folder| Look::Folder(folder.into()));
        assert_eq!(asked.len(), if look.is_some() { 2 } else { 0 });
        let Some(asked) = asked.pop_if(|last| Some(&last.look) == look.as_ref()) else {
            assert_eq!(
                look, None,
                "it is asked where the shell has said where it is"
            );
            return;
        };
        self.tabs_asked += 1;
        match self.tabs_asked % 3 {
            0 => {
                let is_drawn = self.hear(answer(&asked, &[&format!("{start}file")]));
                assert!(is_drawn, "the box has the name");
                self.tabs_answered_at_once += 1;
            }
            1 => self.unanswered = Some(asked),
            _ => self.a_menu(&asked, &start),
        }
    }

    // Opened, and some of the times left open for whatever comes next.
    fn a_menu(&mut self, asked: &CompletionAsked, start: &str) {
        let names = ["one", "two", "six"].map(|end| format!("{start}{end}"));
        // The card a rail shows beside a row is as round as a menu's, and
        // may be there all the while.
        let others = round_cards(&self.drawn());
        self.hear(answer(asked, &names.each_ref().map(String::as_str)));
        let cards = round_cards(&self.drawn());
        // A window may have no room for a row of it.
        let Some(menu) = cards.into_iter().find(|card| !others.contains(card)) else {
            return;
        };
        self.menus_opened += 1;
        // The disk answers for the row the menu opened on, and once late.
        // The disk is asked of the row it opened on, last of all that a menu
        // left open before it had it asked.
        let mut looked_at = self.looked_at.asked_closely();
        let of_its_row = looked_at.pop().expect("the row it opened on is looked at");
        let gone = flux_lookup::Entry::Gone;
        let is_drawn = self.hear(News::Detail(DetailFound {
            asked: of_its_row,
            entry: gone,
        }));
        assert!(is_drawn, "the card beside the menu says it is gone");
        self.input(Input::Key(named(NamedKey::ArrowUp)));
        looked_at.extend(self.looked_at.asked_closely());
        match self.menus_opened % 3 {
            0 => self.input(Input::Key(named(NamedKey::Enter))),
            1 => self.input(Input::Key(named(NamedKey::Escape))),
            _ => return,
        }
        assert!(
            !round_cards(&self.drawn()).contains(&menu),
            "the menu has closed"
        );
        // What the disk says of a row comes after its menu has closed.
        for late in looked_at {
            let entry = flux_lookup::Entry::Unread;
            let is_said = self.hear(News::Detail(DetailFound { asked: late, entry }));
            assert!(!is_said, "no menu is left to say it beside");
        }
    }

    // Not by the dice either. One that runs ends as often as another
    // starts.
    fn a_command_starts_or_ends(&mut self) {
        let count = self.commands_told_of;
        self.commands_told_of += 1;
        let (busy, idle): (Vec<PaneId>, Vec<PaneId>) = self
            .running()
            .into_iter()
            .partition(|pane| self.shells.runs_a_command(*pane));
        let ends = !busy.is_empty() && (count.is_multiple_of(2) || idle.is_empty());
        let among = if ends { &busy } else { &idle };
        let pane = among[count % among.len()];
        if ends {
            let code = EXIT_CODES[count / 2 % EXIT_CODES.len()];
            self.shells.end_command(pane, code);
            // Typed ahead: another has run and ended well by the next take.
            if count.is_multiple_of(3) {
                self.shells.start_command(pane, "ls");
                self.shells.end_command(pane, 0);
                self.failures_typed_past += usize::from(code != 0_i32);
            }
        } else {
            let line = COMMANDS[count % COMMANDS.len()];
            self.shells.start_command(pane, line);
        }
        if count % 4 < 2 {
            self.hear(News::Shell(pane));
        }
    }

    fn runs_each(&mut self, when: &str, actions: &[Action]) {
        for action in actions {
            self.run(*action);
            self.check(&format!("{when}, {action:?}"));
        }
    }

    // A shell that ended may close its tab in the call that brings it in
    // front, so the way back is by the tab's id and not by its place.
    fn a_jump_to_a_tab_and_back(&mut self, when: &str, step: usize) {
        if !step.is_multiple_of(TO_A_TAB_EVERY) {
            return;
        }
        let turn = (step / TO_A_TAB_EVERY) % TO_A_TAB.len();
        let was = self.router.tabs().current_tab().map(Tab::id);
        self.runs_each(when, &TO_A_TAB[turn..=turn]);
        let tabs = self.router.tabs().tabs();
        let place = tabs.iter().position(|tab| Some(tab.id()) == was);
        let back = match place {
            Some(place) if place + 1 == tabs.len() => Action::LastTab,
            Some(place) if place < NUMBERED => TO_A_TAB[place],
            Some(_) | None => return,
        };
        self.runs_each(when, &[back]);
    }

    fn a_drop_a_zoom_and_the_text_keys(&mut self, when: &str, step: usize) {
        if step.is_multiple_of(A_DROP_EVERY) {
            // With no place, as on every system but a Mac: the walk's
            // other steps go as they did. A drop with one is `file_drop.rs`'s.
            self.input(Input::Dropped(Dropped {
                file: PathBuf::from(DROPPED),
                at: None,
            }));
            self.check(&format!("{when}, a file dropped"));
        }
        if step.is_multiple_of(ZOOM_EVERY) {
            self.runs_each(when, &ZOOM);
        }
        if step.is_multiple_of(TEXT_SIZE_EVERY) {
            self.runs_each(when, &TEXT_SIZE);
        }
    }

    fn does_what_the_dice_do_not(&mut self, when: &str, step: usize) {
        if step.is_multiple_of(A_COMMAND_EVERY) {
            self.a_command_starts_or_ends();
            self.check(&format!("{when}, a command"));
        }
        if step.is_multiple_of(AN_ENTER_EVERY) {
            self.an_enter();
            self.check(&format!("{when}, an Enter"));
        }
        if step.is_multiple_of(A_LINES_END_EVERY) {
            self.a_lines_end();
            self.check(&format!("{when}, a line's end"));
        }
        if step.is_multiple_of(A_TAB_EVERY) {
            self.a_tab();
            self.check(&format!("{when}, a Tab"));
        }
        if step.is_multiple_of(A_LOOK_BACK_EVERY) {
            self.a_look_back();
            self.check(&format!("{when}, a look back"));
        }
        if step.is_multiple_of(EDITS_EVERY) {
            for action in EDITS {
                self.run(action);
                self.check(&format!("{when}, {action:?}"));
            }
        }
        if step.is_multiple_of(SCROLLS_EVERY) {
            self.runs_each(when, &SCROLLS);
        }
        if step.is_multiple_of(BLOCKS_EVERY) {
            self.runs_each(when, &BLOCKS);
        }
        self.a_jump_to_a_tab_and_back(when, step);
        self.a_drop_a_zoom_and_the_text_keys(when, step);
        if step.is_multiple_of(SETTINGS_EVERY) {
            self.the_settings_page_comes_and_goes(when);
            self.check(&format!("{when}, the settings page come and gone"));
        }
        if step.is_multiple_of(OVER_EVERY) {
            for action in OVER {
                self.run(action);
                self.check(&format!("{when}, {action:?}"));
            }
        }
        if step.is_multiple_of(FOOT_EVERY) {
            for action in FOOT {
                self.run(action);
                self.foot = !self.foot;
                self.check(&format!("{when}, {action:?}"));
            }
        }
    }

    // The settings page opens in a tab of its own, whose pane gets no
    // shell. It is closed again, and the pane that was in front brought
    // back where it is still open, so the walk goes on from where it was.
    // With no tab to be had nothing opens. A pane whose shell had ended
    // may be closed by either call, as by any.
    fn the_settings_page_comes_and_goes(&mut self, when: &str) {
        let before = every_pane(&self.router);
        let focus = self.router.tabs().current_tab().map(Tab::focus);
        let made = self.shells.made().len();
        // The lines the sidebar's and the footer's keys asked for in the
        // walk so far are not the page's.
        let _the_keys = self.router.asked_to_save();
        self.run(Action::OpenSettings);
        let open = every_pane(&self.router);
        let new: Vec<PaneId> = open
            .into_iter()
            .filter(|pane| !before.contains(pane))
            .collect();
        assert!(new.len() <= 1, "{when}: the page is one pane");
        assert_eq!(
            self.shells.made().len(),
            made,
            "{when}: no shell is made for the page's pane"
        );
        self.called.insert("asked_to_save");
        assert_eq!(
            self.router.asked_to_save(),
            [],
            "{when}: an open page asks for nothing to be saved"
        );
        self.called.insert("asked_of_the_themes");
        assert_eq!(
            self.router.asked_of_the_themes(),
            [],
            "{when}: nor for a color"
        );
        if new.is_empty() {
            return;
        }
        self.run(Action::CloseTab);
        let left = every_pane(&self.router);
        assert!(
            left.iter().all(|pane| before.contains(pane)),
            "{when}: the page is gone, and no pane came of it: {left:?}"
        );
        for _ in 0..self.router.tabs().tabs().len() {
            if self.router.tabs().current_tab().map(Tab::focus) == focus {
                break;
            }
            self.run(Action::NextTab);
        }
    }

    // An action, by one of the three ways there are to run one. The
    // last pane's closing quits, which is the walk's end and not a
    // step of it: and so does closing the last pane whose shell
    // runs, once the ends of the rest are found.
    fn act(&mut self) -> String {
        let running = self.running();
        let tab = self.router.tabs().current_tab();
        let focus = tab.map(Tab::focus);
        let in_front = tab.map_or_default(Tab::pane_ids);
        let action = match self.dice.one_of(&ACTIONS) {
            Action::ClosePane if running.iter().all(|pane| Some(*pane) == focus) => {
                Action::SplitDown
            }
            Action::CloseTab if running.iter().all(|pane| in_front.contains(pane)) => {
                Action::NewTab
            }
            other => other,
        };
        // By the dice alone the search field seldom has the keys
        // when a paste comes, so one paste in three presses on it
        // first, with the full panel brought back where the sidebar
        // is hidden or a rail: only that has the field.
        if action == Action::Paste && self.dice.below(3) == 0 {
            self.show_in_full();
            self.input(Input::PointerMoved(ON_THE_SEARCH));
            self.input(LEFT_PRESS);
            self.input(LEFT_RELEASE);
        }
        match self.dice.below(3) {
            0 => {
                self.run(action);
                format!("{action:?} run")
            }
            1 => {
                self.pick(action);
                format!("{action:?} picked in the menu")
            }
            _ => {
                let chord = chord_of(action);
                self.input(Input::Modifiers(chord.modifiers));
                self.pasting = action == Action::Paste;
                self.input(key_of(chord));
                self.input(Input::Modifiers(Modifiers::default()));
                format!("{action:?} by its key")
            }
        }
    }

    // From hidden the action makes a rail and then the full panel,
    // so twice is enough.
    fn show_in_full(&mut self) {
        for _ in 0..2_u8 {
            if !in_full(&self.router) {
                self.run(Action::SidebarRail);
            }
        }
        assert!(in_full(&self.router), "twice did not bring the panel back");
    }

    // News of a pane's shell: a pane that is open, in front or
    // behind, or one that was closed, whose shell's last wake comes
    // after it, or one whose shell never started.
    fn shell_news(&mut self) -> String {
        let mut panes = every_pane(&self.router);
        panes.extend(self.shells.dropped());
        panes.extend(self.shells.refused());
        let pane = self.dice.one_of(&panes);
        self.hear(News::Shell(pane));
        format!("news of the shell of {pane:?}")
    }

    // A gap between two panes, if the tab in front has one, else the
    // sidebar's edge, if it shows.
    fn drag_something(&mut self) -> String {
        let room = self.room();
        let gap = self
            .router
            .tabs()
            .current_tab()
            .and_then(|tab| tab.gaps(room).into_iter().next());
        let by = Point::new(
            self.dice.between(0, 400) - 200.0,
            self.dice.between(0, 400) - 200.0,
        );
        if let Some(gap) = gap {
            let from = Point::new(
                gap.rect.origin.x + gap.rect.size.width / 2.0,
                gap.rect.origin.y + gap.rect.size.height / 2.0,
            );
            self.drag(from, Point::new(from.x + by.x, from.y + by.y));
            return format!("a gap dragged by {by:?}");
        }
        if !self.router.sidebar().shown() {
            return "nothing to drag".to_owned();
        }
        let from = Point::new(room.origin.x + 1.0, room.origin.y + room.size.height / 2.0);
        self.drag(from, Point::new(from.x + by.x, from.y));
        format!("the sidebar's edge dragged by {}", by.x)
    }

    fn point(&mut self) -> String {
        if self.dice.below(4) == 0 {
            self.input(Input::PointerLeft);
            return "the pointer gone".to_owned();
        }
        let at = self.anywhere();
        self.input(Input::PointerMoved(at));
        let wheel = if self.dice.heads() {
            Wheel::Lines { x: 0.0, y: 3.0 }
        } else {
            Wheel::Distance { x: 4.0, y: -40.0 }
        };
        self.input(Input::Wheel(wheel));
        format!("the pointer at {at:?} and its wheel turned")
    }

    // On the title bar's button, a tab's row, the plus, the search
    // field, a pane or a gap, as the dice have it.
    fn click(&mut self) -> String {
        let anywhere = self.anywhere();
        let at = self.off_the_foots_button(anywhere);
        let button = self.dice.one_of(&BUTTONS);
        self.input(Input::PointerMoved(at));
        self.input(Input::Button {
            button,
            press: Press::Pressed,
        });
        self.input(Input::Button {
            button,
            press: Press::Released,
        });
        format!("{button:?} pressed at {at:?}")
    }

    fn type_something(&mut self) -> String {
        if self.dice.heads() {
            let key = self.dice.one_of(&NAMED);
            self.input(Input::Key(named(key)));
            return format!("{key:?} pressed");
        }
        let text = self.dice.one_of(&TYPED);
        self.input(Input::Key(typed(text)));
        "a key typed".to_owned()
    }

    fn compose(&mut self) -> String {
        self.input(Input::Composing(Composing {
            text: "´".to_owned(),
            marked: Some(0..0),
        }));
        if self.dice.heads() {
            self.input(Input::Composing(Composing::ended()));
            return "text composed and given up".to_owned();
        }
        self.input(Input::Composed(Composed {
            text: "é".to_owned(),
        }));
        "text composed".to_owned()
    }

    fn come_and_go(&mut self) -> String {
        let (went, came) = if self.dice.heads() {
            (Input::FocusLost, Input::FocusGained)
        } else {
            (Input::Hidden, Input::Shown)
        };
        let which = kind(&went);
        self.input(went);
        self.input(came);
        format!("{which} and back")
    }

    // What must hold after anything at all. The sizes are worked out
    // from where the panes lie, and never asked of the router.
    fn check(&self, after: &str) {
        let open: HashSet<PaneId> = every_pane(&self.router).into_iter().collect();
        let alive = self.shells.alive();
        assert_eq!(
            alive.iter().copied().collect::<HashSet<PaneId>>(),
            open,
            "after {after}: a shell for each pane and for no other"
        );
        assert_eq!(alive.len(), open.len(), "after {after}: one each");
        let made: Vec<PaneId> = self.shells.made().iter().map(|made| made.pane).collect();
        assert_eq!(
            made.iter().copied().collect::<HashSet<PaneId>>().len(),
            made.len(),
            "after {after}: no pane's shell is made twice"
        );
        let dropped = self.shells.dropped();
        assert_eq!(
            dropped.iter().copied().collect::<HashSet<PaneId>>().len(),
            dropped.len(),
            "after {after}: none is dropped twice"
        );
        self.check_what_shells_know(after);
        self.check_what_is_kept(after);
        assert_eq!(
            self.shells.sent(),
            [],
            "after {after}: a shell is sent what is typed or pasted, and nothing else"
        );
        assert_eq!(
            (self.shells.scrolled(), self.shells.rested()),
            (Vec::new(), Vec::new()),
            "after {after}: nothing but an input moves a pane's view"
        );
        let on_screen = self.places();
        self.check_sizes(&on_screen, after);
        let list = self.drawn();
        self.check_the_rows(&list, after);
        let mark = 2.0 * self.screen.cell.width;
        let is_a_mark = |clip: Rect| (clip.size.width - mark).abs() < 0.01;
        let grids: Vec<(Point, Option<Rect>, usize)> = list
            .clipped()
            .filter(|(_, clip)| !clip.is_some_and(is_a_mark))
            .filter_map(|(item, clip)| match item {
                Item::CellGrid(grid) => Some((grid.origin, clip, grid.rows.len())),
                Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
            })
            .collect();
        self.check_the_grids(&grids, &on_screen, after);
    }

    // As the pane's shell was told: what is typed in its box is not the walk's
    // to know.
    fn box_grows(&self, pane: PaneId) -> RowsTall {
        let told = self.shells.told_last(pane);
        told.map_or(RowsTall::NONE, |size| size.heights.box_grows)
    }

    // Each shell on screen has its cells and heights by where its pane lies, and
    // each cell the pixels of the screen the window is on, as they
    // were handed in.
    fn check_sizes(&self, on_screen: &[(PaneId, Rect)], after: &str) {
        for (pane, place) in on_screen {
            let grid = holds(*place, self.screen.cell);
            let rows = place.size.height / self.screen.cell.height;
            let box_grows = self.box_grows(*pane);
            let boxs_height = 19.0 + (1.0 + box_grows.get()) * self.screen.cell.height;
            assert!(
                box_grows.is_none()
                    || (box_grows.get() < 10.0 && boxs_height < place.size.height / 2.0 + 0.1),
                "after {after}: {pane:?} in {place:?} has a box that grows by {box_grows:?}"
            );
            assert_eq!(
                self.shells.told_last(*pane),
                Some(TerminalSize {
                    grid,
                    cell_pixels: self.screen.pixels,
                    heights: PaneHeights {
                        over: RowPart::new(rows - f32::from(grid.rows)),
                        strip: RowsTall::new(22.0 / self.screen.cell.height),
                        input_box: RowsTall::new(
                            (19.0 + self.screen.cell.height) / self.screen.cell.height,
                        ),
                        box_grows,
                    },
                }),
                "after {after}: {pane:?}, in {place:?}, on {:?}",
                self.screen
            );
        }
    }

    // A pane whose shell did not start is closed, and so is one
    // whose shell has said that it ended, in the call that asked it;
    // and each shell knows whether its pane is on screen.
    fn check_what_shells_know(&self, after: &str) {
        let open = every_pane(&self.router);
        self.check_the_folders(after);
        for refused in self.shells.refused() {
            assert!(
                !open.contains(&refused),
                "after {after}: {refused:?}, whose shell did not start, is closed"
            );
        }
        for pane in &open {
            assert!(
                !self.shells.said_ended(*pane),
                "after {after}: {pane:?}, whose shell said it has ended, is closed"
            );
        }
        let on_screen = self.places();
        for pane in open {
            assert_eq!(
                self.shells.is_shown(pane),
                on_screen.iter().any(|(shown, _)| *shown == pane),
                "after {after}: {pane:?}'s shell knows whether it is on screen"
            );
        }
    }

    // Each command a take gave, once, whichever take that was, and though its
    // pane closed with it.
    fn check_what_is_kept(&self, after: &str) {
        let mut said = self.shells.said_started();
        let kept = self.keeper.kept().into_iter();
        let mut commands: Vec<String> = kept.map(|(command, _)| command).collect();
        said.sort();
        commands.sort();
        assert_eq!(commands, said, "after {after}: what shells started is kept");
    }

    // Each pane is in the folder its shell said at its last take,
    // whichever take that was, and else in the one it was started in.
    fn check_the_folders(&self, after: &str) {
        let made = self.shells.made();
        let tabs = self.router.tabs().tabs();
        for pane in every_pane(&self.router) {
            let started_in = made
                .iter()
                .find(|made| made.pane == pane)
                .and_then(|made| made.folder.as_deref());
            let said = self.shells.said_folder(pane).map(Path::new);
            let its_own = tabs.iter().find_map(|tab| tab.pane(pane));
            assert_eq!(
                its_own.and_then(Pane::folder),
                said.or(started_in),
                "after {after}: {pane:?} is where its shell says"
            );
        }
    }

    // Each row that has room says what its tab's shells last said, whichever
    // takes those were: the dot in every form, the command where the panel
    // is wide enough for one.
    fn check_the_rows(&self, list: &DrawList, after: &str) {
        let drawn = rows_drawn(list, self.router.theme());
        let has_words = self.panel_in(list) >= 120.0;
        for (tab, row) in self.router.tabs().tabs().iter().zip(drawn) {
            let said = |pane| self.shells.said_of_commands(pane);
            let dots = tab.pane_ids().into_iter().filter_map(|pane| said(pane).1);
            assert_eq!(row.dot, dots.max(), "after {after}: {:?}'s dot", tab.id());
            if has_words {
                let command = said(tab.focus()).0.unwrap_or_default();
                assert_eq!(row.under, command, "after {after}: {:?}", tab.id());
            }
        }
    }

    // A card has something on every row: the row's number. A box is under
    // them: its line, and 8 points over what is typed and under it.
    fn check_the_grids(
        &self,
        grids: &[(Point, Option<Rect>, usize)],
        on_screen: &[(PaneId, Rect)],
        after: &str,
    ) {
        let mut grids = grids.iter();
        for (pane, place) in on_screen {
            let (origin, clip, rows) = grids.next().expect("a grid for each pane");
            let cell = self.screen.cell.height;
            let whole = usize::from(holds(*place, self.screen.cell).rows);
            assert_eq!(*origin, place.origin, "after {after}: {pane:?}");
            let clip = clip.expect("a pane clips");
            if !self.shells.shows_a_box(*pane) {
                assert_eq!((clip, *rows), (*place, whole), "after {after}: {pane:?}");
                continue;
            }
            let its_rows = cell * (1.0 + self.box_grows(*pane).get());
            let above = place.size.height - 19.0 - its_rows;
            assert!(
                (clip.size.height - above).abs() < 0.01,
                "after {after}: {pane:?}"
            );
            let covered = (1..=whole).take_while(|row| cells_tall(*row - 1, cell) < above - 0.01);
            assert_eq!(*rows, covered.count(), "after {after}: {pane:?}");
            let (rows_from, its_clip, _) = grids.next().expect("the box's rows");
            assert!((rows_from.y - (place.bottom() - 9.0 - its_rows)).abs() < 0.01);
            let its_clip = its_clip.expect("they are clipped");
            assert!(
                (its_clip.size.height - its_rows).abs() < 0.01,
                "after {after}: {pane:?}"
            );
        }
        assert!(grids.next().is_none(), "after {after}: and no other");
    }

    // What a step left drawn, for the walk's own counts.
    fn count_what_is_drawn(&mut self) {
        let list = self.drawn();
        if self.panel_in(&list) > self.router.sidebar().room() {
            self.rails_over_the_panes += 1;
        }
        let grown = |(pane, _): &(PaneId, Rect)| {
            self.shells.shows_a_box(*pane) && !self.box_grows(*pane).is_none()
        };
        if self.places().iter().any(grown) {
            self.tall_boxes += 1;
        }
        let rows = rows_drawn(&list, self.router.theme());
        for dot in DOTS {
            if rows.iter().any(|row| row.dot == Some(dot)) {
                *self.dots_drawn.entry(dot).or_default() += 1;
            }
        }
    }

    fn check_the_dots_were_drawn(&self) {
        assert!(self.failures_typed_past > LEAST_FAILURES_TYPED_PAST);
        for dot in DOTS {
            let steps = self.dots_drawn.get(&dot).copied().unwrap_or_default();
            assert!(steps > LEAST_STEPS_WITH_EACH_DOT, "{dot:?}: {steps}");
        }
    }

    fn check_the_wheel_was_turned(&self) {
        assert!(
            self.wheels_over_a_pane > LEAST_WHEELS_OVER_A_PANE,
            "the wheel was turned over a pane: {}",
            self.wheels_over_a_pane
        );
        assert!(
            self.keys_scrolled_a_pane > LEAST_KEYS_THAT_SCROLLED,
            "a key scrolled a pane: {}",
            self.keys_scrolled_a_pane
        );
        assert!(
            self.rests >= LEAST_VIEWS_RESTED,
            "what was typed put a view the wheel had turned at rest: {}",
            self.rests
        );
    }

    fn check_it_typed_in_boxes(&self) {
        for (what, count, least) in [
            ("typed", self.typed_in_boxes, LEAST_TYPED_IN_BOXES),
            ("pasted", self.pastes_to_a_box, LEAST_PASTES_TO_A_BOX),
            ("handed on", self.lines_submitted, LEAST_LINES_SUBMITTED),
            ("asked", self.asks, LEAST_ASKS),
            ("looked back", self.looks_back, LEAST_LOOKS_BACK),
            ("asked for a folder", self.tabs_asked, LEAST_TABS_ASKED),
            (
                "was answered at once",
                self.tabs_answered_at_once,
                LEAST_TABS_ANSWERED_AT_ONCE,
            ),
            ("opened a menu", self.menus_opened, LEAST_MENUS_OPENED),
            ("taller than a row", self.tall_boxes, LEAST_TALL_BOXES),
        ] {
            assert!(count >= least, "{what}: {count}");
        }
    }

    fn check_it_pasted(&self) {
        assert!(
            self.pastes_to_a_pane > LEAST_PASTES_TO_A_PANE,
            "the walk pasted to a pane: {}",
            self.pastes_to_a_pane
        );
        assert!(
            self.pastes_to_the_field > LEAST_PASTES_TO_THE_FIELD,
            "and to the search field: {}",
            self.pastes_to_the_field
        );
        assert!(
            self.drops_to_a_pane > 0,
            "no file dropped went to a pane's program"
        );
    }

    // What the walk came to, and then every tab closed.
    fn end(&mut self) {
        self.input(Input::QuitRequested);
        self.check("the window's close button");
        for method in METHODS {
            assert!(self.called.contains(method), "`{method}` was never called");
        }
        assert_eq!(self.given.len(), INPUT_KINDS, "{:?}", self.given);
        assert_eq!(self.heard.len(), NEWS_KINDS, "{:?}", self.heard);
        assert!(
            self.keys_sent > LEAST_KEYS_SENT,
            "keys reached shells: {}",
            self.keys_sent
        );
        assert!(
            self.texts_sent > LEAST_TEXTS_SENT,
            "and so did text an input method made: {}",
            self.texts_sent
        );
        assert!(
            self.only_new_pixels >= STEPS / TO_THE_TWIN_EVERY,
            "the window came to a screen of the same cell and other pixels: {}",
            self.only_new_pixels
        );
        assert!(
            self.shells.refused().len() > 20,
            "shells did not start: {}",
            self.shells.refused().len()
        );
        let found = self.shells.ends_said();
        assert!(
            self.ends_found_at_news > LEAST_ENDS_FOUND_EACH_WAY,
            "shells' ends were found at news of them: {}",
            self.ends_found_at_news
        );
        assert!(
            found - self.ends_found_at_news > LEAST_ENDS_FOUND_EACH_WAY,
            "and by a take that no news of them asked for: {}",
            found - self.ends_found_at_news
        );
        self.check_it_typed_in_boxes();
        self.check_the_wheel_was_turned();
        self.check_it_pasted();
        assert!(
            self.rails_over_the_panes > LEAST_RAILS_OVER_THE_PANES,
            "a rail was open over the panes: {}",
            self.rails_over_the_panes
        );
        self.shells.start_again();
        while !every_pane(&self.router).is_empty() {
            self.run(Action::CloseTab);
            self.check("a tab closed at the end");
        }
        assert_eq!(self.shells.alive(), [], "nothing is left running");
        assert_eq!(
            self.shells.dropped().len(),
            self.shells.made().len(),
            "every shell made was dropped"
        );
    }
}

// Every card with a menu's corners.
fn round_cards(list: &DrawList) -> Vec<Rect> {
    let outlined = list
        .shaped()
        .filter(|(_, radius, outline)| outline.is_some() && *radius > 9.0);
    outlined.map(|(rect, ..)| rect).collect()
}

// Whatever is done, by whichever of `Router`'s public methods
// and in whatever order: every pane has its one shell, no shell
// outlives its pane, and each shell on screen has been told what its
// pane holds as it is drawn. That a method which changes the tabs
// or the layout ends by keeping the panes is the compiler's to hold:
// the state is behind a door that hands it out to be changed only
// with the keep after (`router/door.rs`). What this walk holds
// is that the keep does its job after every kind of call: a change
// it missed would leave a pane with no shell, or a shell at an old
// size. The cell is not behind the door, and a new one is held here
// alone: a call handed another cell must leave every shell on screen
// the size its place then holds, and a call handed the same cell in
// other pixels must leave every shell on screen told those.
// Now and then no shell can be started, for a while: a pane opened
// then is closed again, so the same holds. (The first shell of a
// walk always starts: the one pane that would stay open without one
// has its own tests.)
// And now and then a shell ends by itself, with news of it or with
// that news still on its way: its pane is closed in the call that
// first asks the shell, whichever call that is, so no pane open
// after a call has a shell that said it ended. (The last shell that
// runs is never ended: that quits, and has its own tests.)
#[test]
fn through_a_long_walk_every_pane_has_its_one_shell_told_what_its_place_holds() {
    for action in Action::ALL {
        assert!(
            [Action::Quit, Action::OpenSettings].contains(action)
                || ACTIONS.contains(action)
                || OVER.contains(action)
                || FOOT.contains(action)
                || EDITS.contains(action)
                || SCROLLS.contains(action)
                || BLOCKS.contains(action)
                || TO_A_TAB.contains(action)
                || ZOOM.contains(action)
                || TEXT_SIZE.contains(action),
            "{action:?} is not in the walk"
        );
    }
    for seed in [2, 3, 11] {
        let mut walk = Walk::new(WINDOW, seed);
        walk.check("the start");
        let mut most_panes = 0;
        let mut not_told = None;
        for step in 0..STEPS {
            if step % TO_THE_TWIN_EVERY == 0 {
                for screen in [PLAIN, TWIN] {
                    let did = walk.move_to(screen);
                    walk.check(&format!("before step {step} of seed {seed}, {did}"));
                }
            }
            if step % TO_A_FOLDER_EVERY == 0 {
                not_told = walk.a_shell_goes_to_a_folder();
                walk.check(&format!(
                    "before step {step} of seed {seed}, a folder gone to"
                ));
            }
            walk.does_what_the_dice_do_not(&format!("before step {step} of seed {seed}"), step);
            let did = walk.step();
            if let Some((pane, folder)) = not_told
                && walk.shells.said_folder(pane) == Some(folder)
            {
                walk.folders_found_by_another_take += 1;
                not_told = None;
            }
            walk.count_what_is_drawn();
            assert!(!walk.router.quitting(), "the walk closes no last pane");
            walk.check(&format!("step {step} of seed {seed}, {did}"));
            most_panes = most_panes.max(every_pane(&walk.router).len());
        }
        assert!(
            walk.folders_found_by_another_take > LEAST_FOLDERS_FOUND_BY_ANOTHER_TAKE,
            "folders were found by a take no news asked for: {}",
            walk.folders_found_by_another_take
        );
        walk.check_the_dots_were_drawn();
        assert!(most_panes > 8, "the walk opened panes: {most_panes}");
        assert!(
            walk.shells.dropped().len() > 20,
            "and closed them: {}",
            walk.shells.dropped().len()
        );
        walk.end();
    }
}

// The same on a window too small for a split: each tab's one pane,
// sized as tabs come and go.
#[test]
fn a_walk_in_a_window_too_small_to_split_keeps_each_tabs_one_shell() {
    let small = WindowShape {
        size: Size::new(320.0, 100.0),
        ..WINDOW
    };
    let mut walk = Walk::new(small, 7);
    for step in 0..200_u16 {
        let action = match walk.dice.below(5) {
            0 => Action::NewTab,
            1 => Action::SplitRight,
            2 => Action::SplitDown,
            3 => Action::NextTab,
            _ => Action::PrevTab,
        };
        walk.run(action);
        walk.check(&format!("step {step}, {action:?}"));
    }
    assert_eq!(
        walk.shells.made().len(),
        every_pane(&walk.router).len(),
        "one shell a tab, and a refused split made none"
    );
}
