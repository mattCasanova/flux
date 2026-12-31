use std::path::PathBuf;
use std::sync::Arc;

use flux_config::{Change, Footer, Session, Sidebar as SidebarSettings};
use flux_font::Families;
use flux_input::Modifiers;
use flux_keys::{Keyboard, Keymap};
use flux_math::{Padding, Point, Size};
use flux_mux::Mux;
use flux_notices::Notices;
use flux_theme::{Theme, ThemeListed};
use flux_views::{MainArea, Sidebar, SidebarForm, TerminalStyle};

use super::as_left::AsLeft;
use super::bars::Sliding;
use super::blink::Blink;
use super::colors::Colors;
use super::mouse::Reports;
use super::selecting::Selects;
use crate::branches::EngineBranches;
use crate::changes::EngineChanges;
use crate::clipboard::EngineClipboard;
use crate::completion::EngineCompletions;
use crate::contents::Contents;
use crate::history::{EngineHistory, SharedHistory};
use crate::live::{FaceNamed, Live, PaneRules};
use crate::menu_link::MenuLink;
use crate::over::Over;
use crate::paths::EnginePaths;
use crate::shell::MakeShell;

// What the views need of the window: its size, and how much of its
// top left the system's own buttons cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowShape {
    pub size: Size,
    pub buttons_width: f32,
}

// What a state is made from: the window as it opened, what the
// settings say, the home folder, and who makes a pane's shell.
#[derive(Debug)]
pub struct StateStart {
    pub window: WindowShape,
    pub keymap: Keymap,
    // What a key typed to a shell is read by: the platform's
    // keyboard, and on a Mac which Option keys the settings make
    // Alt.
    pub keyboard: Keyboard,
    pub home: Option<PathBuf>,
    pub theme: Theme,
    // As the settings name it. None is Flux's own.
    pub theme_named: Option<String>,
    pub sidebar: SidebarSettings,
    // The room kept clear round the panes: `[window]`'s padding.
    pub padding: Padding,
    // How the terminal's text is drawn, as the settings say it.
    pub terminal: TerminalStyle,
    // The font the renderer was made with: `[font]`'s family and line
    // height.
    pub face: FaceNamed,
    // How many lines a pane keeps of what has left its screen:
    // `[scrollback] lines`.
    pub scrollback_lines: usize,
    // `[input] color` and `[completion] show_hidden`.
    pub rules: PaneRules,
    // The strip at the window's foot: `[footer]`.
    pub footer: Footer,
    // `[session] restore`.
    pub keeps_tabs: bool,
    // Where the settings are saved, for the settings page to say. None
    // where nothing names their folder.
    pub settings_file: Option<PathBuf>,
    pub shells: Box<dyn MakeShell>,
    // What a paste reads: the system's clipboard, or what stands in
    // for it in a test.
    pub clipboard: Box<dyn EngineClipboard>,
    pub branches: Box<dyn EngineBranches>,
    pub changes: Box<dyn EngineChanges>,
    pub completions: Box<dyn EngineCompletions>,
    pub paths: Box<dyn EnginePaths>,
    pub history: Box<dyn EngineHistory>,
}

// Everything Flux knows, with no window and no GPU, and no more: it
// takes no input and routes nothing. Its fields are for the files
// beside it, which are handed it by the router: to read at any
// time, and to change only through the door (`door.rs`), which keeps
// the one there is. Nothing outside the router can name it.
#[derive(Debug)]
pub(super) struct State {
    pub(super) window: WindowShape,
    // Whether the window has the keyboard, as its last input of the
    // two says (`FocusGained`, `FocusLost`).
    pub(super) window_has_keyboard: bool,
    pub(super) pointer: Option<Point>,
    // Where a press last closed a tab, while the pointer has not moved
    // since (`tab_buttons.rs`).
    pub(super) closed_at: Option<Point>,
    pub(super) modifiers: Modifiers,
    pub(super) keymap: Keymap,
    pub(super) keyboard: Keyboard,
    pub(super) home: Option<PathBuf>,
    pub(super) mux: Mux,
    pub(super) theme: Theme,
    // The theme the window is on, by the name the settings file takes, and
    // what the file last named: as `face` and `face_said` are.
    pub(super) theme_named: Option<String>,
    pub(super) theme_said: Option<String>,
    // Every theme there is to pick from, as the thread that looks at the
    // settings last listed them. None until it has.
    pub(super) themes: Arc<[ThemeListed]>,
    // The fonts installed, for the settings page to offer. None until
    // the renderer's list is heard.
    pub(super) fonts: Arc<Families>,
    pub(super) sidebar: Sidebar,
    pub(super) main_area: MainArea,
    // The palette, or the sheet of keys, while one is open.
    pub(super) over: Over,
    pub(super) footer: Footer,
    // `restore`: the tabs are kept for the next start. Off, a picture of
    // them is given to no one.
    pub(super) session: Session,
    pub(super) blink: Blink,
    pub(super) sliding: Sliding,
    // What the settings file last said of what a running window takes: a
    // change to the file is told from it.
    pub(super) live: Live,
    pub(super) face_said: FaceNamed,
    // The terminal's font the window is to have, which is the renderer's:
    // the engine asks for it after every change.
    pub(super) face: FaceNamed,
    pub(super) settings_file: Option<PathBuf>,
    // The lines of the settings file a press on the settings page asked
    // for, until the engine takes them for the writer.
    pub(super) to_save: Vec<Change>,
    pub(super) as_left: AsLeft,
    // What the settings file's last read said it could not use: said on
    // screen when it changes, and not again at every read.
    pub(super) problems: Vec<String>,
    pub(super) colors: Colors,
    pub(super) notices: Notices,
    pub(super) menu_bar: MenuLink,
    pub(super) quitting: bool,
    pub(super) contents: Contents,
    // Whether a menu was open over a pane at the last keep.
    pub(super) menu_is_open: bool,
    pub(super) selects: Selects,
    pub(super) reports: Reports,
    pub(super) clipboard: Box<dyn EngineClipboard>,
    pub(super) branches: Box<dyn EngineBranches>,
    pub(super) changes: Box<dyn EngineChanges>,
    pub(super) completions: Box<dyn EngineCompletions>,
    pub(super) paths: Box<dyn EnginePaths>,
    pub(super) history: SharedHistory,
}

impl State {
    // `tabs` is one tab whose pane starts at home, as the old Flux's
    // shell did, or the tabs Flux closed with. Nothing fills a pane yet:
    // the door, which makes the state, keeps the panes before anyone
    // sees it.
    pub(super) fn new(start: StateStart, tabs: Mux) -> Self {
        Self {
            window: start.window,
            // Taken as having it until the window says it has not: a
            // window opens with the keyboard, and one that opened
            // without and was never told so shows a cursor as if
            // typed at, which is less wrong than a window with the
            // keyboard that shows none to type at.
            window_has_keyboard: true,
            pointer: None,
            closed_at: None,
            modifiers: Modifiers::default(),
            keymap: start.keymap,
            keyboard: start.keyboard,
            mux: tabs,
            home: start.home,
            theme: start.theme,
            theme_said: start.theme_named.clone(),
            theme_named: start.theme_named,
            themes: Arc::from([]),
            fonts: Arc::default(),
            sidebar: Sidebar::new(sidebar_form(start.sidebar), start.sidebar.width)
                .with_animate(start.sidebar.animate),
            main_area: MainArea::new(start.padding),
            over: Over::default(),
            footer: start.footer,
            session: Session {
                restore: start.keeps_tabs,
            },
            live: Live {
                sidebar: start.sidebar,
                padding: start.padding,
                terminal: start.terminal,
                scrollback_lines: start.scrollback_lines,
                rules: start.rules,
                footer: start.footer,
                keeps_tabs: start.keeps_tabs,
            },
            face_said: start.face.clone(),
            face: start.face,
            settings_file: start.settings_file,
            to_save: Vec::new(),
            as_left: AsLeft::default(),
            problems: Vec::new(),
            colors: Colors::default(),
            notices: Notices::new(),
            menu_bar: MenuLink::new(),
            quitting: false,
            blink: Blink::default(),
            sliding: Sliding::default(),
            menu_is_open: false,
            selects: Selects::default(),
            reports: Reports::default(),
            contents: Contents::new(
                (start.terminal, start.scrollback_lines, start.rules),
                start.shells,
            ),
            clipboard: start.clipboard,
            branches: start.branches,
            changes: start.changes,
            completions: start.completions,
            paths: start.paths,
            history: SharedHistory::new(start.history),
        }
    }
}

pub(super) const fn sidebar_form(settings: SidebarSettings) -> SidebarForm {
    match (settings.shown, settings.rail) {
        (false, as_rail) => SidebarForm::Hidden { as_rail },
        (true, true) => SidebarForm::Rail,
        (true, false) => SidebarForm::Full,
    }
}
