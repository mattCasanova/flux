//! Scene pictures: the renderer's own screens in fixed states, each
//! written as a PNG. A change that must not move a pixel is run
//! before and after, and the two folders compared byte for byte:
//!
//! ```sh
//! FLUX_SCENES_DIR=/tmp/before cargo test --release -p flux-renderer --test scenes
//! # ...change the drawing code...
//! FLUX_SCENES_DIR=/tmp/after cargo test --release -p flux-renderer --test scenes
//! diff -rq /tmp/before /tmp/after
//! ```
//!
//! What it covers: the sidebar and its card, the history panel, the
//! completion menu and its card, the find bar, the overlay (sheets
//! and palettes), a settings page with each control, input bars,
//! pane grids (styles, cursors, headers, the padding's color frame
//! after frame), pane frames, and all of them at once. It also
//! writes, as text, the places the app's pointer handling asks for.
//! What it does not: anything not on [`GROUPS`], text in fonts other
//! than Menlo and the system's, and what the app draws by calling
//! these in an order no scene uses. Identical pictures say the
//! scenes here did not change, no more.
//!
//! Without `FLUX_SCENES_DIR` the test returns at once. Each picture is
//! drawn by a renderer of its own (but for a film, whose frames are
//! one renderer's), so no scene depends on what another left in the
//! glyph cache, and each is drawn on every [`STAGES`] entry.

// Helpers here unwrap and index as tests do. Clippy lets code under
// `cfg(test)` do that, and does not take an integration test's
// helpers for such code unless the file says so.
#![cfg(test)]

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use flux_renderer::{
    AltBgPolicy, CardLine, CardTone, Control, CursorStyle, GlyphStyle, HistoryPanel, HistoryRow,
    INPUT_PREFIX_COLS, Icon, InputBar, InputPaint, KeyHint, MenuDetail, NoticeTone, OverlayPanel,
    OverlayRow, OverlaySection, PageHit, PageRow, PageView, PaneView, PopupKind, Renderer, RowPart,
    SidebarCard, SidebarEntry, SidebarLook, Sweep, TabStatus,
};
use flux_types::{
    CellData, CellFlags, Color, Rect, ResolvedTheme, StickyHeader, TerminalGrid, UiColors, num,
};

/// A screen to draw on: the window in pixels, the terminal font's
/// size in pixels, and how many pixels a point of the UI is.
#[derive(Clone, Copy)]
struct Stage {
    name: &'static str,
    width: u32,
    height: u32,
    font: f32,
    ui: f32,
    /// Draw in a theme whose colors all differ: see [`distinct`].
    distinct: bool,
}

/// A plain screen and a 2x one, each also with the UI a quarter
/// larger (sizes that do not land on whole pixels by themselves),
/// and the plain screen again in colors that all differ.
const STAGES: [Stage; 5] = [
    Stage {
        name: "1x",
        width: 900,
        height: 640,
        font: 14.0,
        ui: 1.0,
        distinct: false,
    },
    Stage {
        name: "1x-ui1.25",
        width: 900,
        height: 640,
        font: 14.0,
        ui: 1.25,
        distinct: false,
    },
    Stage {
        name: "2x",
        width: 1800,
        height: 1280,
        font: 28.0,
        ui: 2.0,
        distinct: false,
    },
    Stage {
        name: "2x-ui2.5",
        width: 1800,
        height: 1280,
        font: 28.0,
        ui: 2.5,
        distinct: false,
    },
    Stage {
        name: "1x-distinct",
        width: 900,
        height: 640,
        font: 14.0,
        ui: 1.0,
        distinct: true,
    },
];

impl Stage {
    /// `points` of the window's layout in pixels on this screen.
    fn px(self, points: f32) -> f32 {
        points * self.font / 14.0
    }

    const fn window(self) -> (f32, f32) {
        (
            num::f32_from_u32(self.width),
            num::f32_from_u32(self.height),
        )
    }

    /// The height of the titlebar, where the sidebar and panes start.
    fn top(self) -> f32 {
        self.px(34.0)
    }
}

/// The chrome's colors with every one different from every other.
/// In the default theme some are equal, and two of those swapped
/// would not show.
fn distinct(mut ui: UiColors) -> UiColors {
    let all = [
        &mut ui.accent,
        &mut ui.divider,
        &mut ui.cursor,
        &mut ui.cursor_text,
        &mut ui.selection,
        &mut ui.block_selected,
        &mut ui.search_match,
        &mut ui.search_focus,
        &mut ui.scrollbar_thumb,
        &mut ui.scrollbar_track,
        &mut ui.tab_bg,
        &mut ui.tab_text,
        &mut ui.tab_focused_bg,
        &mut ui.tab_focused_text,
        &mut ui.sidebar_running,
        &mut ui.sidebar_finished,
        &mut ui.sidebar_failed,
        &mut ui.sidebar_bell,
        &mut ui.sidebar_blocked,
        &mut ui.titlebar_bg,
        &mut ui.input_text,
        &mut ui.input_dim,
        &mut ui.popup_bg,
        &mut ui.popup_selected_bg,
        &mut ui.popup_selected_text,
        &mut ui.popup_directory,
        &mut ui.popup_file,
        &mut ui.popup_symlink,
        &mut ui.notice_bg,
        &mut ui.notice_text,
        &mut ui.sticky_bg,
        &mut ui.sticky_failed_bg,
        &mut ui.sticky_text,
        &mut ui.sticky_failed_text,
        &mut ui.pane_accent,
        &mut ui.input_rule,
        &mut ui.input_prompt,
    ];
    for (at, color) in all.into_iter().enumerate() {
        let n = num::f32_from_usize(at + 1);
        *color = Color::new(
            (n * 0.137 + 0.11).fract(),
            (n * 0.291 + 0.23).fract(),
            (n * 0.413 + 0.37).fract(),
            color.a,
        );
    }
    ui
}

/// Takes the pictures of one stage into a folder, and keeps the name
/// of each.
struct Camera {
    dir: PathBuf,
    stage: Stage,
    taken: Vec<String>,
}

impl Camera {
    /// A new renderer for this stage, its text in `style` where a
    /// cell asks for none.
    fn renderer(&self, style: GlyphStyle) -> Renderer {
        let stage = self.stage;
        let mut renderer =
            Renderer::new_headless(stage.width, stage.height, "Menlo", stage.font, 1.2, style)
                .expect("scenes need a GPU: no headless renderer could be built");
        let mut theme = ResolvedTheme::default();
        if stage.distinct {
            theme.ui = distinct(theme.ui);
        }
        renderer.set_clear_color(theme.background);
        renderer.set_ui_theme(theme.ui);
        renderer.set_ui_scale(stage.ui);
        renderer.set_content_top(stage.top());
        renderer.set_padding(stage.px(8.0), stage.px(8.0));
        renderer
    }

    /// Write what `renderer` shows now as `<name>@<stage>.png`.
    fn snap(&mut self, name: &str, renderer: &mut Renderer) {
        let frame = renderer.capture().unwrap();
        let path = self.dir.join(format!("{name}@{}.png", self.stage.name));
        frame.write_png(&path).unwrap();
        self.taken.push(name.to_string());
    }

    /// Draw one scene on a new renderer and write it.
    fn shot(&mut self, name: &str, draw: impl FnOnce(&mut Renderer, Stage)) {
        self.shot_in(name, GlyphStyle::Regular, draw);
    }

    /// As [`Self::shot`], with the terminal's text in `style` where a
    /// cell asks for none.
    fn shot_in(&mut self, name: &str, style: GlyphStyle, draw: impl FnOnce(&mut Renderer, Stage)) {
        let mut renderer = self.renderer(style);
        draw(&mut renderer, self.stage);
        self.snap(name, &mut renderer);
    }
}

/// A group of scenes: what it shows, and the function that takes them.
type Group = (&'static str, fn(&mut Camera));

/// Every group of scenes. A new screen, or a new state of one, goes
/// on this list.
const GROUPS: [Group; 25] = [
    ("sidebar", sidebar_scenes),
    ("sidebar rail", sidebar_rail_scenes),
    ("sidebar bars", sidebar_sweep_scenes),
    ("sidebar drawn again", sidebar_again_scenes),
    ("card", card_scenes),
    ("history", history_scenes),
    ("menu", menu_scenes),
    ("menu detail", menu_detail_scenes),
    ("find bar", find_bar_scenes),
    ("menu and find bar in turn", menu_and_find_scenes),
    ("overlay sheets", sheet_scenes),
    ("overlay palettes", palette_scenes),
    ("overlay windows", overlay_window_scenes),
    ("overlay rows marked and replaced", overlay_marked_scenes),
    ("page", page_scenes),
    ("page controls", control_scenes),
    ("input bars", input_bar_scenes),
    ("pane text", pane_text_scenes),
    ("pane cursors", pane_cursor_scenes),
    ("pane cursors on marked cells", cursor_on_cell_scenes),
    ("pane colors", pane_padding_scenes),
    ("pane colors, frame after frame", padding_vote_film),
    ("pane frames", frame_scenes),
    ("pane frames, four panes", four_pane_scenes),
    ("window", window_scenes),
];

/// How many pictures [`GROUPS`] takes on one stage. A scene added or
/// taken away changes this number by hand: a list that lost scenes
/// by accident does not pass.
const SCENES_PER_STAGE: usize = 228;

/// With `FLUX_SCENES_DIR` set, write every scene on every stage into
/// that folder. The stages are drawn side by side, each on a thread
/// of its own.
#[test]
fn scenes_are_written_when_asked() {
    let Some(dir) = std::env::var_os("FLUX_SCENES_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::thread::scope(|scope| {
        for stage in STAGES {
            let dir = dir.clone();
            scope.spawn(move || take_every_scene(dir, stage));
        }
    });
}

/// Take every group's scenes on one stage, and write what cannot be
/// seen in a picture beside them.
fn take_every_scene(dir: PathBuf, stage: Stage) {
    let mut camera = Camera {
        dir,
        stage,
        taken: Vec::new(),
    };
    for (_, group) in GROUPS {
        group(&mut camera);
    }
    let names: HashSet<&String> = camera.taken.iter().collect();
    assert_eq!(
        names.len(),
        camera.taken.len(),
        "two scenes on {} have one name: the second overwrote the first",
        stage.name
    );
    assert_eq!(
        camera.taken.len(),
        SCENES_PER_STAGE,
        "the number of scenes on {} has changed: if that was meant, change SCENES_PER_STAGE",
        stage.name
    );
    let places = places_text(&camera);
    std::fs::write(
        camera.dir.join(format!("places@{}.txt", stage.name)),
        places,
    )
    .unwrap();
}

// ---- sidebar ----

const STATUSES: [TabStatus; 7] = [
    TabStatus::Idle,
    TabStatus::Running,
    TabStatus::Waiting,
    TabStatus::Finished,
    TabStatus::Failed,
    TabStatus::Bell,
    TabStatus::NeedsYou,
];

const TAB_TITLES: [(&str, &str, &str); 5] = [
    ("flux", "master · ~/src/flux", "⌘1"),
    ("pr-pilates", "feat/checkout · ~/src/sites", "⌘2"),
    ("~", "", "⌘3"),
    (
        "a-tab-with-a-title-much-too-long-for-any-panel-to-hold",
        "a second line that is also far too long to be shown whole in the panel",
        "",
    ),
    ("api", "claude · main", "⌘10"),
];

const TAB_ICONS: [Icon; 3] = [Icon::SquareTerminal, Icon::Settings, Icon::Terminal];

/// `count` tabs: every status, title length and icon in turn.
fn tabs(count: usize) -> Vec<SidebarEntry> {
    (0..count)
        .map(|at| {
            let (title, subtitle, hint) = TAB_TITLES[at % TAB_TITLES.len()];
            SidebarEntry {
                title: title.into(),
                subtitle: subtitle.into(),
                status: STATUSES[at % STATUSES.len()],
                icon: TAB_ICONS[at % TAB_ICONS.len()],
                hint: hint.into(),
                sweep: None,
            }
        })
        .collect()
}

/// A panel `width` points wide under the titlebar.
fn look(stage: Stage, width: f32, labels: f32, floating: bool) -> SidebarLook {
    SidebarLook {
        width: stage.px(width),
        top: stage.top(),
        labels,
        floating,
    }
}

struct SidebarCase {
    name: &'static str,
    count: usize,
    focused: usize,
    hovered: Option<usize>,
    /// The panel's width in points, how far its words show, and
    /// whether it lies over the panes.
    look: (f32, f32, bool),
}

const SIDEBAR_CASES: [SidebarCase; 12] = [
    SidebarCase {
        name: "sidebar-empty",
        count: 0,
        focused: 0,
        hovered: None,
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-one",
        count: 1,
        focused: 0,
        hovered: None,
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-statuses",
        count: 7,
        focused: 2,
        hovered: None,
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-hovered",
        count: 7,
        focused: 2,
        hovered: Some(4),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-hovered-focused",
        count: 7,
        focused: 1,
        hovered: Some(1),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-hovered-long",
        count: 7,
        focused: 0,
        hovered: Some(3),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-no-focus",
        count: 7,
        focused: 99,
        hovered: None,
        look: (320.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-more-than-fit",
        count: 40,
        focused: 3,
        hovered: Some(5),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-narrow",
        count: 7,
        focused: 1,
        hovered: Some(1),
        look: (96.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-too-narrow",
        count: 7,
        focused: 1,
        hovered: Some(2),
        look: (30.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-half-open",
        count: 7,
        focused: 1,
        hovered: Some(3),
        look: (150.0, 0.5, true),
    },
    SidebarCase {
        name: "sidebar-floating",
        count: 7,
        focused: 1,
        hovered: Some(3),
        look: (240.0, 1.0, true),
    },
];

fn sidebar_scenes(camera: &mut Camera) {
    for case in SIDEBAR_CASES {
        camera.shot(case.name, |renderer, stage| {
            let (width, labels, floating) = case.look;
            renderer.set_sidebar(
                &tabs(case.count),
                case.focused,
                case.hovered,
                look(stage, width, labels, floating),
            );
        });
    }
}

/// The panel as a rail, and at the two widths either side of where
/// its words start to show.
fn sidebar_rail_scenes(camera: &mut Camera) {
    for (name, labels, floating) in [
        ("sidebar-rail", 0.0, false),
        ("sidebar-rail-words-hidden", 0.04, true),
        ("sidebar-rail-words-faint", 0.06, true),
    ] {
        camera.shot(name, |renderer, stage| {
            let rail = SidebarLook {
                width: renderer.sidebar_rail_width(),
                top: stage.top(),
                labels,
                floating,
            };
            renderer.set_sidebar(&tabs(7), 1, Some(2), rail);
        });
    }
}

const SWEEPS: [Sweep; 9] = [
    Sweep::Filled(0.0),
    Sweep::Filled(0.33),
    Sweep::Filled(1.0),
    Sweep::Filled(7.0),
    Sweep::Sliding(0.0),
    Sweep::Sliding(0.1),
    Sweep::Sliding(0.5),
    Sweep::Sliding(0.9),
    Sweep::Sliding(1.0),
];

/// The working bar in each of its kinds, in a full panel and one too
/// narrow to have a track.
fn sidebar_sweep_scenes(camera: &mut Camera) {
    for (name, width) in [
        ("sidebar-bars", 240.0),
        ("sidebar-bars-wide", 400.0),
        ("sidebar-bars-no-track", 30.0),
    ] {
        camera.shot(name, |renderer, stage| {
            let mut entries = tabs(SWEEPS.len());
            for (entry, sweep) in entries.iter_mut().zip(SWEEPS) {
                entry.sweep = Some(sweep);
            }
            renderer.set_sidebar(&entries, 4, Some(1), look(stage, width, 1.0, false));
        });
    }
}

// ---- card ----

fn card_line(icon: Option<Icon>, text: &str, tone: CardTone, keep_end: bool) -> CardLine {
    CardLine {
        icon,
        text: text.into(),
        tone,
        keep_end,
    }
}

/// A card with every kind of line.
fn full_card(status: TabStatus) -> SidebarCard {
    SidebarCard {
        state: Some((status, "Running for 2 minutes".into())),
        lines: vec![
            card_line(None, "cargo test --workspace", CardTone::Strong, false),
            card_line(Some(Icon::Folder), "~/src/flux", CardTone::Plain, true),
            card_line(Some(Icon::GitBranch), "chore/gates", CardTone::Plain, false),
            card_line(Some(Icon::Terminal), "zsh", CardTone::Dim, false),
        ],
    }
}

/// Lines too long for the widest card: one cut at its end, one at
/// its start.
fn long_card() -> SidebarCard {
    let long = "/Users/someone/src/a/very/deep/tree/of/folders/that/goes/on/and/on/to/the/end";
    SidebarCard {
        state: Some((
            TabStatus::Failed,
            "Failed with a very long explanation of what went wrong and where it did".into(),
        )),
        lines: vec![
            card_line(Some(Icon::Folder), long, CardTone::Plain, true),
            card_line(Some(Icon::Folder), long, CardTone::Plain, false),
            card_line(None, long, CardTone::Dim, true),
            card_line(None, "short", CardTone::Strong, true),
        ],
    }
}

/// Each card with where it is asked for: its left and top in points.
fn card_cases() -> Vec<(&'static str, SidebarCard, f32, f32)> {
    let plain = SidebarCard {
        state: None,
        lines: vec![
            card_line(None, "notes", CardTone::Strong, false),
            card_line(None, "~/Documents/notes", CardTone::Plain, true),
        ],
    };
    let chip_only = SidebarCard {
        state: Some((TabStatus::Waiting, "Waiting for you".into())),
        lines: Vec::new(),
    };
    let mut cases = vec![
        ("card-full", full_card(TabStatus::Running), 240.0, 60.0),
        ("card-no-chip", plain.clone(), 240.0, 60.0),
        ("card-chip-only", chip_only, 240.0, 60.0),
        ("card-long", long_card(), 240.0, 60.0),
        ("card-idle-chip", full_card(TabStatus::Idle), 240.0, 60.0),
        (
            "card-at-the-bottom",
            full_card(TabStatus::Bell),
            240.0,
            5000.0,
        ),
        ("card-above-the-top", plain, 240.0, -50.0),
        ("card-little-room", long_card(), 440.0, 60.0),
        ("card-no-room", full_card(TabStatus::Running), 560.0, 60.0),
        ("card-nothing-to-say", SidebarCard::default(), 240.0, 60.0),
    ];
    for (name, status) in [
        ("card-finished", TabStatus::Finished),
        ("card-needs-you", TabStatus::NeedsYou),
    ] {
        cases.push((name, full_card(status), 96.5, 120.5));
    }
    cases
}

fn card_scenes(camera: &mut Camera) {
    for (name, card, left, top) in card_cases() {
        camera.shot(name, |renderer, stage| {
            renderer.set_sidebar(&tabs(3), 0, Some(1), look(stage, left, 1.0, false));
            renderer.set_sidebar_card(Some(&card), stage.px(left), stage.px(top));
        });
    }
}

// ---- history panel ----

const COMMANDS: [(&str, &str); 6] = [
    ("git status --short", "2 minutes ago"),
    (
        "cargo clippy --workspace --all-targets -- -D warnings",
        "1 hour ago",
    ),
    ("for f in *.rs\ndo\n  wc -l $f\ndone", "yesterday"),
    ("ls", ""),
    (
        "rsync -avz --delete --exclude target --exclude .git ~/src/flux/ backup:/srv/flux/",
        "3 weeks ago, on a Tuesday",
    ),
    ("echo 日本語 ❯ ok", "just now"),
];

fn history_rows(count: usize) -> Vec<HistoryRow> {
    COMMANDS
        .iter()
        .cycle()
        .take(count)
        .map(|(command, when)| HistoryRow {
            command: (*command).into(),
            when: (*when).into(),
        })
        .collect()
}

fn key_hints(count: usize) -> Vec<KeyHint> {
    [
        (vec!["↑", "↓"], "to navigate"),
        (vec!["↵"], "to run"),
        (vec!["esc"], "to close"),
        (vec!["ctrl", "R"], "to search again"),
        (vec![], "and words with no key"),
    ]
    .into_iter()
    .cycle()
    .take(count)
    .map(|(keys, does)| KeyHint {
        keys: keys.into_iter().map(String::from).collect(),
        does: does.into(),
    })
    .collect()
}

struct HistoryCase {
    name: &'static str,
    rows: usize,
    selected: Option<usize>,
    hints: usize,
    /// The panel's left edge and width, in points.
    span: (f32, f32),
}

const HISTORY_CASES: [HistoryCase; 9] = [
    HistoryCase {
        name: "history-no-rows",
        rows: 0,
        selected: None,
        hints: 3,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-one",
        rows: 1,
        selected: Some(0),
        hints: 3,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-many",
        rows: 9,
        selected: Some(4),
        hints: 3,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-none-lit",
        rows: 6,
        selected: None,
        hints: 2,
        span: (100.5, 500.0),
    },
    HistoryCase {
        name: "history-no-hints",
        rows: 6,
        selected: Some(5),
        hints: 0,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-more-hints-than-fit",
        rows: 3,
        selected: Some(2),
        hints: 12,
        span: (0.0, 640.0),
    },
    HistoryCase {
        name: "history-narrow",
        rows: 6,
        selected: Some(1),
        hints: 3,
        span: (300.0, 230.0),
    },
    HistoryCase {
        name: "history-very-narrow",
        rows: 6,
        selected: Some(1),
        hints: 3,
        span: (300.0, 70.0),
    },
    HistoryCase {
        name: "history-lit-off-list",
        rows: 2,
        selected: Some(9),
        hints: 1,
        span: (20.0, 400.0),
    },
];

fn history_scenes(camera: &mut Camera) {
    for case in HISTORY_CASES {
        camera.shot(case.name, |renderer, stage| {
            let (_, height) = stage.window();
            let panel = HistoryPanel {
                x: stage.px(case.span.0),
                bottom: height - stage.px(60.0),
                width: stage.px(case.span.1),
                title: "History · matching “cargo” in a title long enough to be cut somewhere"
                    .into(),
                rows: history_rows(case.rows),
                selected: case.selected,
                hints: key_hints(case.hints),
            };
            renderer.set_history_panel(Some(&panel));
        });
    }
}

// ---- completion menu ----

fn candidates(count: usize) -> Vec<(String, PopupKind)> {
    [
        ("audits/", PopupKind::Directory),
        ("plan-2026-10-22.md", PopupKind::File),
        ("current", PopupKind::Symlink),
        ("fifo", PopupKind::Other),
        (
            "a-directory-with-a-very-long-name-indeed-longer-than-any-menu-will-show/",
            PopupKind::Directory,
        ),
        ("日本語.txt", PopupKind::File),
    ]
    .into_iter()
    .cycle()
    .take(count)
    .map(|(name, kind)| (name.to_string(), kind))
    .collect()
}

fn detail(path: &str, facts: &[&str], mode: Option<&str>) -> MenuDetail {
    MenuDetail {
        path: path.into(),
        facts: facts.iter().map(|fact| (*fact).to_string()).collect(),
        mode: mode.map(str::to_string),
    }
}

struct MenuCase {
    name: &'static str,
    count: usize,
    selected: usize,
    /// The pane's left edge and width in points, the cursor's column,
    /// and the top of the cursor's row in points.
    place: (f32, f32, usize, f32),
}

const MENU_CASES: [MenuCase; 11] = [
    MenuCase {
        name: "menu-one",
        count: 1,
        selected: 0,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-kinds",
        count: 4,
        selected: 1,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-long-name",
        count: 6,
        selected: 4,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-lit-off-list",
        count: 3,
        selected: 9,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-at-the-right-edge",
        count: 4,
        selected: 3,
        place: (0.0, 640.0, 70, 400.0),
    },
    MenuCase {
        name: "menu-at-the-top",
        count: 6,
        selected: 0,
        place: (0.0, 640.0, 10, 40.0),
    },
    MenuCase {
        name: "menu-in-a-right-pane",
        count: 4,
        selected: 2,
        place: (320.5, 310.0, 12, 400.0),
    },
    MenuCase {
        name: "menu-narrow-pane",
        count: 6,
        selected: 4,
        place: (100.0, 200.0, 4, 400.0),
    },
    MenuCase {
        name: "menu-no-room-for-kinds",
        count: 2,
        selected: 0,
        place: (100.0, 120.0, 4, 400.0),
    },
    MenuCase {
        name: "menu-too-narrow",
        count: 2,
        selected: 0,
        place: (100.0, 40.0, 4, 400.0),
    },
    MenuCase {
        name: "menu-many",
        count: 14,
        selected: 13,
        place: (0.0, 640.0, 20, 420.0),
    },
];

fn show_menu(renderer: &mut Renderer, stage: Stage, case: &MenuCase, detail: Option<&MenuDetail>) {
    let (x, width, col, row_y) = case.place;
    renderer.set_autocomplete_popup(
        &candidates(case.count),
        case.selected,
        [stage.px(x), stage.px(width)],
        col,
        stage.px(row_y),
        detail,
    );
}

fn menu_scenes(camera: &mut Camera) {
    for case in MENU_CASES {
        camera.shot(case.name, |renderer, stage| {
            show_menu(renderer, stage, &case, None);
        });
    }
    camera.shot("menu-none", |renderer, stage| {
        show_menu(renderer, stage, &MENU_CASES[1], None);
        renderer.set_autocomplete_popup(&[], 0, [0.0, 400.0], 3, 300.0, None);
    });
}

/// Each card beside the menu, with the menu it stands beside.
fn detail_cases() -> Vec<(&'static str, usize, MenuDetail)> {
    let long = "crates/flux-terminal/src/state/a-folder-with-a-long-name/and-another/search.rs";
    let facts = ["Directory · 12 items", "Changed 2 days ago"];
    vec![
        (
            "detail-full",
            1,
            detail("plans/laravel-rust/", &facts, Some("rwxr-xr-x")),
        ),
        (
            "detail-path-only",
            1,
            detail("plans/laravel-rust/", &[], None),
        ),
        ("detail-facts-only", 1, detail("", &facts, None)),
        ("detail-mode-only", 1, detail("", &[], Some("rw-r--r--"))),
        (
            "detail-long-path",
            1,
            detail(long, &facts, Some("rw-r--r--")),
        ),
        ("detail-empty", 1, detail("", &[], None)),
        (
            "detail-on-the-left",
            4,
            detail("plans/", &facts, Some("rwx------")),
        ),
        (
            "detail-by-the-top",
            5,
            detail(long, &facts, Some("rwx------")),
        ),
        (
            "detail-cut-to-its-room",
            6,
            detail(long, &facts, Some("rwxr-xr-x")),
        ),
        ("detail-no-room", 7, detail("plans/", &facts, None)),
        (
            "detail-last-row",
            10,
            detail(
                "plans/",
                &["A long fact that is cut where the card ends, as any line is"],
                None,
            ),
        ),
    ]
}

fn menu_detail_scenes(camera: &mut Camera) {
    for (name, case, detail) in detail_cases() {
        camera.shot(name, |renderer, stage| {
            show_menu(renderer, stage, &MENU_CASES[case], Some(&detail));
        });
    }
}

fn find_bar_scenes(camera: &mut Camera) {
    let long = "a query so long that the bar it is typed into is wider than the window ".repeat(3);
    for (name, query, position, total) in [
        ("find-empty", "", None, 0),
        ("find-no-matches", "zzz", None, 0),
        ("find-at-a-match", "cargo", Some(3), 12),
        ("find-no-position", "cargo", None, 12),
        ("find-long", long.as_str(), Some(1), 1),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_search_bar(query, position, total);
        });
    }
}

// ---- overlay ----

fn section(heading: Option<&str>, rows: &[(&str, &str)]) -> OverlaySection {
    OverlaySection {
        heading: heading.map(str::to_string),
        rows: rows
            .iter()
            .map(|(label, hint)| OverlayRow {
                label: (*label).into(),
                hint: (*hint).into(),
            })
            .collect(),
    }
}

/// The shortcut sheet's content: headed groups of different lengths.
fn sheet_sections() -> Vec<OverlaySection> {
    vec![
        section(
            Some("Tabs"),
            &[
                ("New tab", "Cmd+T"),
                ("Close tab", "Cmd+W"),
                ("Next tab", "Ctrl+Tab"),
                ("Previous tab", "Ctrl+Shift+Tab"),
            ],
        ),
        section(
            Some("Panes"),
            &[
                ("Split right", "Cmd+D"),
                ("Split down", "Cmd+Shift+D"),
                ("A label with no shortcut", ""),
                ("", "Hint only"),
            ],
        ),
        section(None, &[("Find", "Cmd+F"), ("Settings", "Cmd+,")]),
        section(
            Some("A heading much longer than any of the rows under it, to be cut"),
            &[(
                "Zoom the pane in focus until it fills the window",
                "Cmd+Shift+Enter",
            )],
        ),
        section(
            Some("Text"),
            &[
                ("Bigger", "Cmd+="),
                ("Smaller", "Cmd+-"),
                ("Reset", "Cmd+0"),
            ],
        ),
    ]
}

fn sheet(columns: usize) -> OverlayPanel {
    OverlayPanel {
        title: "Keyboard shortcuts".into(),
        sections: sheet_sections(),
        columns,
        footer: "Esc to close · every shortcut can be changed in the settings file".into(),
        ..OverlayPanel::default()
    }
}

fn palette(query: &str, rows: usize, selected: Option<usize>) -> OverlayPanel {
    let all = [
        ("Split right", "Cmd+D"),
        ("Change theme", ""),
        ("Open settings", "Cmd+,"),
        (
            "Toggle the sidebar and keep it that way from now on, in every window",
            "Cmd+B",
        ),
        ("Close tab", "Cmd+W"),
    ];
    let rows: Vec<_> = all.iter().copied().cycle().take(rows).collect();
    OverlayPanel {
        title: "Commands".into(),
        query: Some(query.into()),
        sections: vec![section(None, &rows)],
        selected,
        columns: 1,
        footer: "↑↓ to move · Enter to run".into(),
        min_column_cells: 56,
        clear_backdrop: false,
    }
}

fn sheet_scenes(camera: &mut Camera) {
    let mut bare = sheet(1);
    bare.title = String::new();
    bare.footer = String::new();
    bare.sections.truncate(1);
    let mut clear = sheet(2);
    clear.clear_backdrop = true;
    let empty = OverlayPanel {
        title: "Nothing here".into(),
        columns: 1,
        ..OverlayPanel::default()
    };
    for (name, panel) in [
        ("sheet-one-column", sheet(1)),
        ("sheet-two-columns", sheet(2)),
        ("sheet-three-columns", sheet(3)),
        ("sheet-four-columns", sheet(4)),
        ("sheet-no-columns-asked", sheet(0)),
        ("sheet-bare", bare),
        ("sheet-clear-backdrop", clear),
        ("sheet-empty", empty),
    ] {
        camera.shot(name, |renderer, _| renderer.set_overlay(Some(&panel)));
    }
}

fn palette_scenes(camera: &mut Camera) {
    let long = "W".repeat(90);
    let mut no_footer = palette("the", 3, Some(1));
    no_footer.footer = String::new();
    no_footer.min_column_cells = 0;
    for (name, panel, hover) in [
        ("palette-empty-query", palette("", 5, Some(0)), None),
        ("palette-typed", palette("split", 5, Some(2)), None),
        ("palette-hovered", palette("split", 5, Some(2)), Some(4)),
        (
            "palette-hover-on-selected",
            palette("s", 5, Some(3)),
            Some(3),
        ),
        ("palette-hover-off-list", palette("s", 2, Some(0)), Some(40)),
        ("palette-nothing-selected", palette("x", 4, None), Some(1)),
        ("palette-no-results", palette("zzz", 0, None), None),
        ("palette-long-query", palette(&long, 3, Some(0)), None),
        ("palette-more-than-fit", palette("a", 60, Some(2)), None),
        ("palette-no-footer", no_footer, None),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_overlay(Some(&panel));
            renderer.set_overlay_hover(hover);
        });
    }
}

/// Panels in windows too small for them: more columns, then cut.
fn overlay_window_scenes(camera: &mut Camera) {
    for (name, panel, window) in [
        ("sheet-short-window", sheet(1), (900.0, 300.0)),
        ("sheet-very-short-window", sheet(2), (900.0, 150.0)),
        ("sheet-narrow-window", sheet(2), (300.0, 600.0)),
        ("sheet-tiny-window", sheet(3), (120.0, 90.0)),
        (
            "palette-narrow-window",
            palette("split", 5, Some(4)),
            (260.0, 400.0),
        ),
        (
            "palette-short-window",
            palette("split", 9, Some(8)),
            (700.0, 170.0),
        ),
    ] {
        camera.shot(name, |renderer, stage| {
            renderer.resize(
                num::u32_from_f32(stage.px(window.0)),
                num::u32_from_f32(stage.px(window.1)),
            );
            renderer.set_overlay(Some(&panel));
            renderer.set_overlay_hover(Some(1));
        });
    }
}

// ---- page ----

fn page_row(label: &str, detail: &str, control: Control) -> PageRow {
    PageRow {
        label: label.into(),
        detail: detail.into(),
        control,
    }
}

/// A row for each kind of control, in each of its states.
fn control_rows() -> Vec<PageRow> {
    let text = |value: &str, editing| Control::Text {
        value: value.into(),
        editing,
    };
    let swatch = |hex: &str, editing| Control::Swatch {
        color: Color::new(0.48, 0.64, 0.97, 0.4),
        hex: hex.into(),
        editing,
    };
    vec![
        page_row(
            "Theme",
            "Colors for the whole window",
            Control::Choice("Tokyo Night".into()),
        ),
        page_row("Text size", "In points", Control::Stepper("14".into())),
        page_row("Font", "Any monospace font", text("JetBrains Mono", false)),
        page_row(
            "Font, being typed",
            "",
            text("A name far too long for its field to show", true),
        ),
        page_row(
            "Restore tabs",
            "Reopen tabs and splits on launch",
            Control::Toggle(true),
        ),
        page_row("Show sidebar", "", Control::Toggle(false)),
        page_row(
            "Accent",
            "Focused tab, prompt, headings",
            swatch("#7aa2f7", false),
        ),
        page_row("Accent, being typed", "", swatch("#7aa", true)),
        page_row(
            "Settings file",
            "Everything here is saved to it",
            Control::Button("Open".into()),
        ),
        page_row("Version", "Nothing to change on this row", Control::None),
        page_row(
            "A label much too long for the room its row has beside the control",
            "And under it a line of explanation that is longer still and is cut as well",
            Control::Choice("A choice with a very long name, cut at the field's width".into()),
        ),
    ]
}

fn page(rows: Vec<PageRow>, focus: Option<usize>, first_row: usize) -> PageView {
    PageView {
        sections: [
            "Appearance",
            "Theme and colors",
            "Sidebar",
            "Session",
            "Keys",
        ]
        .map(String::from)
        .to_vec(),
        section: 1,
        heading: "Theme and colors".into(),
        rows,
        focus,
        footer: "~/.config/flux/config.toml".into(),
        first_row,
    }
}

/// The page's area: the window under the titlebar, right of a
/// sidebar `left` points wide.
fn page_area(stage: Stage, left: f32) -> Rect {
    let (width, height) = stage.window();
    Rect::new(
        stage.px(left),
        stage.top(),
        width - stage.px(left),
        height - stage.top(),
    )
}

fn page_scenes(camera: &mut Camera) {
    let mut crowded = page(control_rows(), None, 0);
    crowded.sections = (0..40).map(|at| format!("Section {at}")).collect();
    crowded.section = 39;
    crowded.footer = String::new();
    crowded.heading =
        "A heading that is far too long for the page it stands at the top of".repeat(2);
    for (name, view, left) in [
        ("page-top", page(control_rows(), Some(1), 0), 0.0),
        ("page-scrolled", page(control_rows(), Some(4), 3), 0.0),
        (
            "page-scrolled-to-the-end",
            page(control_rows(), None, 9),
            0.0,
        ),
        (
            "page-scrolled-past-the-end",
            page(control_rows(), Some(0), 30),
            0.0,
        ),
        ("page-no-rows", page(Vec::new(), None, 0), 0.0),
        (
            "page-beside-a-sidebar",
            page(control_rows(), Some(0), 0),
            240.5,
        ),
        ("page-narrow", page(control_rows(), Some(2), 1), 520.0),
        ("page-crowded", crowded, 0.0),
    ] {
        camera.shot(name, |renderer, stage| {
            renderer.set_page(Some(&view), page_area(stage, left), None);
        });
    }
    camera.shot("page-taken-down", |renderer, stage| {
        renderer.set_page(
            Some(&page(control_rows(), None, 0)),
            page_area(stage, 0.0),
            None,
        );
        renderer.set_page(None, page_area(stage, 0.0), None);
    });
}

/// The page with the pointer on each thing that marks it.
fn control_scenes(camera: &mut Camera) {
    for (name, hover) in [
        ("page-hover-section", PageHit::Section(3)),
        ("page-hover-chosen-section", PageHit::Section(1)),
        ("page-hover-row", PageHit::Row(4, RowPart::Body)),
        ("page-hover-focused-row", PageHit::Row(2, RowPart::Body)),
        ("page-hover-choice", PageHit::Row(0, RowPart::Control)),
        ("page-hover-less", PageHit::Row(1, RowPart::Less)),
        ("page-hover-more", PageHit::Row(1, RowPart::More)),
        ("page-hover-field", PageHit::Row(2, RowPart::Control)),
        (
            "page-hover-field-being-typed",
            PageHit::Row(3, RowPart::Control),
        ),
        ("page-hover-toggle", PageHit::Row(5, RowPart::Control)),
        ("page-hover-swatch", PageHit::Row(6, RowPart::Control)),
        ("page-hover-page", PageHit::Page),
    ] {
        camera.shot(name, |renderer, stage| {
            let view = page(control_rows(), Some(2), 0);
            renderer.set_page(Some(&view), page_area(stage, 0.0), Some(hover));
        });
    }
    camera.shot("page-hover-button", |renderer, stage| {
        let view = page(control_rows(), None, 5);
        let hover = PageHit::Row(8, RowPart::Control);
        renderer.set_page(Some(&view), page_area(stage, 0.0), Some(hover));
    });
}

// ---- input bars ----

fn bar(
    stage: Stage,
    text: &str,
    cursor: Option<(usize, usize)>,
    paint: Vec<InputPaint>,
) -> InputBar {
    InputBar {
        origin: [stage.px(20.5), stage.px(200.0)],
        width: stage.px(600.0),
        text: text.into(),
        cursor,
        paint,
    }
}

const fn paint(start: usize, end: usize, color: Option<Color>, underline: bool) -> InputPaint {
    InputPaint {
        start,
        end,
        color,
        underline,
    }
}

/// A command word in one color, a path underlined, and dim text
/// after the cursor: what is offered but not yet typed.
fn painted() -> Vec<InputPaint> {
    vec![
        paint(0, 3, Some(Color::new(0.5, 0.9, 0.5, 1.0)), false),
        paint(4, 14, None, true),
        paint(14, 22, Some(Color::new(0.5, 0.5, 0.6, 1.0)), false),
        paint(30, 900, Some(Color::new(1.0, 0.3, 0.3, 1.0)), true),
    ]
}

const TYPED: &str = "git crates/ab/ghost-text and more";
const LINES: &str = "for f in *.rs\ndo\n  wc -l $f # 日本語\ndone";

struct InputCase {
    name: &'static str,
    /// The text, and how many times over it is typed.
    text: (&'static str, usize),
    cursor: Option<(usize, usize)>,
    /// Whether parts of the text have paint of their own.
    painted: bool,
    /// How the cursor is drawn, and whether it is in the on half of
    /// a blink.
    how: (CursorStyle, bool),
}

const BLOCK: (CursorStyle, bool) = (CursorStyle::Block, true);
const UNDERLINE: (CursorStyle, bool) = (CursorStyle::Underline, true);

const INPUT_CASES: [InputCase; 12] = [
    InputCase {
        name: "input-empty",
        text: ("", 1),
        cursor: Some((0, 0)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-typed",
        text: (TYPED, 1),
        cursor: Some((0, 14)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-cursor-on-a-letter",
        text: (TYPED, 1),
        cursor: Some((0, 5)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-not-in-focus",
        text: (TYPED, 1),
        cursor: None,
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-painted",
        text: (TYPED, 1),
        cursor: Some((0, 14)),
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-painted-cursor-on-underline",
        text: (TYPED, 1),
        cursor: Some((0, 6)),
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-underline-cursor",
        text: (TYPED, 1),
        cursor: Some((0, 6)),
        painted: true,
        how: UNDERLINE,
    },
    InputCase {
        name: "input-cursor-blinked-off",
        text: (TYPED, 1),
        cursor: Some((0, 6)),
        painted: true,
        how: (CursorStyle::Block, false),
    },
    InputCase {
        name: "input-lines",
        text: (LINES, 1),
        cursor: Some((2, 4)),
        painted: true,
        how: BLOCK,
    },
    InputCase {
        name: "input-lines-underline-cursor",
        text: (LINES, 1),
        cursor: Some((3, 4)),
        painted: false,
        how: UNDERLINE,
    },
    InputCase {
        name: "input-long",
        text: ("x", 300),
        cursor: Some((0, 300)),
        painted: false,
        how: BLOCK,
    },
    InputCase {
        name: "input-cursor-off-the-text",
        text: (TYPED, 1),
        cursor: Some((5, 2)),
        painted: false,
        how: BLOCK,
    },
];

fn input_bar_scenes(camera: &mut Camera) {
    for case in INPUT_CASES {
        camera.shot(case.name, |renderer, stage| {
            let text = case.text.0.repeat(case.text.1);
            let paint = if case.painted { painted() } else { Vec::new() };
            renderer.set_cursor(case.how.0, case.how.1);
            renderer.set_input_bars(&[bar(stage, &text, case.cursor, paint)]);
        });
    }
    camera.shot("input-two-bars", |renderer, stage| {
        let mut narrow = bar(stage, TYPED, None, Vec::new());
        narrow.origin = [stage.px(400.0), stage.px(320.0)];
        narrow.width = stage.px(9.0);
        let wide = bar(stage, LINES, Some((1, 2)), painted());
        renderer.set_input_bars(&[wide, narrow]);
    });
}

// ---- pane grids ----

/// A grid filling `area` (in points), every cell blank in the
/// theme's colors.
fn grid_in(renderer: &Renderer, stage: Stage, area: (f32, f32)) -> TerminalGrid {
    let theme = ResolvedTheme::default();
    let cell = renderer.cell_metrics();
    let cols = num::usize_from_f32(stage.px(area.0) / cell.width);
    let rows = num::usize_from_f32(stage.px(area.1) / cell.height);
    let mut grid = TerminalGrid::new(cols, rows);
    grid.cells.fill(CellData {
        fg: theme.foreground,
        bg: theme.background,
        ..CellData::default()
    });
    grid
}

/// Write `text` from (`row`, `col`), each cell as `like` but for its
/// character; what does not fit the row is left out.
fn write(grid: &mut TerminalGrid, at: (usize, usize), text: &str, like: CellData) {
    let (row, col) = at;
    if row >= grid.rows {
        return;
    }
    for (offset, character) in text.chars().enumerate() {
        if col + offset >= grid.cols {
            break;
        }
        grid.set(row, col + offset, CellData { character, ..like });
    }
}

/// A cell in the theme's colors with these flags.
fn cell(flags: CellFlags) -> CellData {
    let theme = ResolvedTheme::default();
    CellData {
        character: ' ',
        fg: theme.foreground,
        bg: theme.background,
        flags,
    }
}

const fn colored(fg: Color, bg: Color, flags: CellFlags) -> CellData {
    CellData {
        character: ' ',
        fg,
        bg,
        flags,
    }
}

/// A screen of text in every style, color and width.
fn styled_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (600.0, 400.0));
    let red = Color::new(0.9, 0.3, 0.3, 1.0);
    let blue = Color::new(0.1, 0.2, 0.5, 1.0);
    let lines = [
        ("plain text, gjpqy ÀÉÎõü", cell(CellFlags::empty())),
        ("bold text, gjpqy", cell(CellFlags::BOLD)),
        ("italic text, gjpqy", cell(CellFlags::ITALIC)),
        (
            "bold italic text",
            cell(CellFlags::BOLD | CellFlags::ITALIC),
        ),
        ("underlined text and a link", cell(CellFlags::UNDERLINE)),
        (
            "bold underlined",
            cell(CellFlags::BOLD | CellFlags::UNDERLINE),
        ),
        (
            "dim and hidden flags",
            cell(CellFlags::DIM | CellFlags::HIDDEN),
        ),
        (
            "red on blue, underlined",
            colored(red, blue, CellFlags::UNDERLINE),
        ),
        ("selected text", cell(CellFlags::SELECTION)),
        ("a search match", cell(CellFlags::SEARCH_MATCH)),
        (
            "the match in focus",
            cell(CellFlags::SEARCH_MATCH | CellFlags::SEARCH_FOCUS),
        ),
        (
            "selected red on blue",
            colored(red, blue, CellFlags::SELECTION),
        ),
        (
            "│ ├── box ─┤ ▁▂▃▄▅▆▇█ ░▒▓  ❯ ✓ ✗ … →",
            cell(CellFlags::empty()),
        ),
        (
            "\u{0}nul cells\u{0}\u{0}between",
            colored(red, blue, CellFlags::empty()),
        ),
    ];
    for (row, (text, like)) in lines.into_iter().enumerate() {
        write(&mut grid, (row, 2), text, like);
    }
    for (index, character) in "日本語漢字".chars().enumerate() {
        let wide = cell(CellFlags::WIDE_CHAR);
        write(&mut grid, (15, 2 + index * 2), &character.to_string(), wide);
    }
    write(
        &mut grid,
        (16, 0),
        &"wraps-to-the-edge ".repeat(20),
        cell(CellFlags::empty()),
    );
    grid
}

const fn view(stage_origin: [f32; 2], bottom_anchor: bool, show_cursor: bool) -> PaneView {
    PaneView {
        origin: stage_origin,
        bottom_anchor,
        show_cursor,
        drives_clear_color: false,
    }
}

fn sticky(command: &str, failed: bool, running: bool) -> StickyHeader {
    StickyHeader {
        command: command.into(),
        failed,
        running,
    }
}

fn pane_text_scenes(camera: &mut Camera) {
    camera.shot("pane-styles", |renderer, stage| {
        let grid = styled_grid(renderer, stage);
        renderer.set_pane_grid(
            1,
            &grid,
            view([stage.px(8.0), stage.px(42.0)], false, false),
        );
    });
    camera.shot_in(
        "pane-styles-italic-font",
        GlyphStyle::Italic,
        |renderer, stage| {
            let grid = styled_grid(renderer, stage);
            renderer.set_pane_grid(
                1,
                &grid,
                view([stage.px(8.5), stage.px(42.25)], false, false),
            );
        },
    );
    let long = "cargo test --workspace -- --nocapture ".repeat(8);
    for (name, header) in [
        ("pane-header", sticky("cargo build", false, false)),
        ("pane-header-failed", sticky("false", true, false)),
        ("pane-header-running", sticky("sleep 100", false, true)),
        ("pane-header-failed-running-long", sticky(&long, true, true)),
    ] {
        camera.shot(name, |renderer, stage| {
            let mut grid = styled_grid(renderer, stage);
            grid.sticky_header = Some(header);
            renderer.set_pane_grid(
                1,
                &grid,
                view([stage.px(8.0), stage.px(42.0)], false, false),
            );
        });
    }
    camera.shot("pane-no-cells", |renderer, stage| {
        let grid = TerminalGrid::new(0, 0);
        renderer.set_pane_grid(1, &grid, view([stage.px(8.0), stage.px(42.0)], true, true));
    });
}

struct CursorCase {
    name: &'static str,
    /// The cursor's (col, row), and whether the program hid it.
    cursor: Option<(usize, usize)>,
    hidden: bool,
    /// How the renderer is told to draw a cursor, and whether it is
    /// in the on half of a blink.
    how: (CursorStyle, bool),
    /// Whether the pane is anchored on its last line, and whether it
    /// shows the cursor.
    pane: (bool, bool),
}

const CURSOR_CASES: [CursorCase; 9] = [
    CursorCase {
        name: "pane-cursor-block",
        cursor: Some((4, 1)),
        hidden: false,
        how: (CursorStyle::Block, true),
        pane: (false, true),
    },
    CursorCase {
        name: "pane-cursor-on-colors",
        cursor: Some((6, 7)),
        hidden: false,
        how: (CursorStyle::Block, true),
        pane: (false, true),
    },
    CursorCase {
        name: "pane-cursor-underline",
        cursor: Some((7, 4)),
        hidden: false,
        how: (CursorStyle::Underline, true),
        pane: (false, true),
    },
    CursorCase {
        name: "pane-cursor-underline-on-colors",
        cursor: Some((6, 7)),
        hidden: false,
        how: (CursorStyle::Underline, true),
        pane: (false, true),
    },
    CursorCase {
        name: "pane-cursor-hidden",
        cursor: Some((4, 1)),
        hidden: true,
        how: (CursorStyle::Block, true),
        pane: (false, true),
    },
    CursorCase {
        name: "pane-cursor-blinked-off",
        cursor: Some((4, 1)),
        hidden: false,
        how: (CursorStyle::Block, false),
        pane: (false, true),
    },
    CursorCase {
        name: "pane-cursor-not-shown",
        cursor: Some((4, 1)),
        hidden: false,
        how: (CursorStyle::Block, true),
        pane: (false, false),
    },
    CursorCase {
        name: "pane-anchored-on-its-text",
        cursor: Some((0, 3)),
        hidden: false,
        how: (CursorStyle::Block, true),
        pane: (true, true),
    },
    CursorCase {
        name: "pane-anchored-no-cursor",
        cursor: None,
        hidden: false,
        how: (CursorStyle::Underline, true),
        pane: (true, true),
    },
];

fn pane_cursor_scenes(camera: &mut Camera) {
    for case in CURSOR_CASES {
        camera.shot(case.name, |renderer, stage| {
            let mut grid = styled_grid(renderer, stage);
            grid.cursor = case.cursor;
            grid.cursor_hidden = case.hidden;
            renderer.set_cursor(case.how.0, case.how.1);
            let origin = [stage.px(8.0), stage.px(42.0)];
            renderer.set_pane_grid(1, &grid, view(origin, case.pane.0, case.pane.1));
        });
    }
    camera.shot("pane-anchored-cursor-past-its-text", |renderer, stage| {
        let mut grid = grid_in(renderer, stage, (600.0, 400.0));
        write(&mut grid, (0, 0), "❯ echo one", cell(CellFlags::empty()));
        write(&mut grid, (1, 0), "one", cell(CellFlags::BOLD));
        grid.cursor = Some((0, 2));
        renderer.set_pane_grid(1, &grid, view([stage.px(8.0), stage.px(42.0)], true, true));
    });
}

/// A grid a full-screen program painted: its own background all
/// round, a status line along the foot.
fn program_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (860.0, 560.0));
    let paper = Color::new(0.16, 0.12, 0.10, 1.0);
    let ink = Color::new(0.9, 0.85, 0.7, 1.0);
    grid.cells.fill(colored(ink, paper, CellFlags::empty()));
    write(
        &mut grid,
        (0, 0),
        "~ a full-screen program",
        colored(ink, paper, CellFlags::ITALIC),
    );
    let foot = grid.rows.saturating_sub(1);
    let bar = "-- INSERT --".to_string() + &" ".repeat(grid.cols);
    write(
        &mut grid,
        (foot, 0),
        &bar,
        colored(paper, ink, CellFlags::BOLD),
    );
    grid.cursor = Some((3, 2));
    grid
}

/// The pane that decides the window's own color: under a
/// full-screen program by each rule, and scrolled into history.
fn pane_padding_scenes(camera: &mut Camera) {
    let fixed = AltBgPolicy::Fixed(Color::new(0.3, 0.0, 0.3, 1.0));
    for (name, policy, bottom_anchor, offset) in [
        ("pane-program-sync", AltBgPolicy::Sync, false, 0),
        ("pane-program-theme", AltBgPolicy::Theme, false, 0),
        ("pane-program-fixed", fixed, false, 0),
        ("pane-scrolled", AltBgPolicy::Sync, true, 40),
        ("pane-scrolled-to-the-top", AltBgPolicy::Sync, true, 500),
        ("pane-shell-owns-the-color", AltBgPolicy::Sync, true, 0),
    ] {
        camera.shot(name, |renderer, stage| {
            renderer.set_alt_bg_policy(policy);
            renderer.set_scrolled_background(Some(Color::new(0.1, 0.1, 0.2, 1.0)));
            let mut grid = program_grid(renderer, stage);
            grid.display_offset = offset;
            grid.history_size = 200;
            let pane = PaneView {
                origin: [stage.px(8.0), stage.px(42.0)],
                bottom_anchor,
                show_cursor: true,
                drives_clear_color: true,
            };
            renderer.set_pane_grid(1, &grid, pane);
        });
    }
}

// ---- the whole window ----

/// Two panes side by side (or one over the other) with their frames,
/// the one in focus bordered.
fn split(renderer: &mut Renderer, stage: Stage, side_by_side: bool, focus_first: bool) {
    let (width, height) = stage.window();
    let pad = stage.px(8.0);
    let room = Rect::new(
        pad,
        stage.top() + pad,
        width - pad * 2.0,
        height - stage.top() - pad * 2.0,
    );
    let outer = Rect::new(0.0, stage.top(), width, height - stage.top());
    let gap = stage.px(9.0);
    let (first, gutter, second) = if side_by_side {
        let half = ((room.width - gap) * 0.5).floor();
        (
            Rect::new(room.x, room.y, half, room.height),
            Rect::new(room.x + half, room.y, gap, room.height),
            Rect::new(
                room.x + half + gap,
                room.y,
                room.width - half - gap,
                room.height,
            ),
        )
    } else {
        let half = ((room.height - gap) * 0.5).floor();
        (
            Rect::new(room.x, room.y, room.width, half),
            Rect::new(room.x, room.y + half, room.width, gap),
            Rect::new(
                room.x,
                room.y + half + gap,
                room.width,
                room.height - half - gap,
            ),
        )
    };
    let focused = if focus_first { first } else { second };
    renderer.set_pane_frames(&[gutter], Some(focused), room, outer);
    for (id, pane) in [(1, first), (2, second)] {
        let mut grid = styled_grid(renderer, stage);
        grid.cursor = Some((2, 3));
        let origin = [pane.x, pane.y];
        renderer.set_pane_grid(id, &grid, view(origin, false, pane == focused));
    }
}

fn window_scenes(camera: &mut Camera) {
    for (name, side_by_side, focus_first) in [
        ("window-split-right-focus-left", true, true),
        ("window-split-right-focus-right", true, false),
        ("window-split-down-focus-top", false, true),
        ("window-split-down-focus-bottom", false, false),
    ] {
        camera.shot(name, |renderer, stage| {
            split(renderer, stage, side_by_side, focus_first);
        });
    }
    camera.shot("window-one-pane-no-border", |renderer, stage| {
        let (width, height) = stage.window();
        let room = Rect::new(0.0, stage.top(), width, height - stage.top());
        renderer.set_pane_frames(&[], Some(room), room, room);
    });
    camera.shot("window-everything", everything);
}

/// Every layer at once, each over the ones painted before it.
fn everything(renderer: &mut Renderer, stage: Stage) {
    let (width, height) = stage.window();
    split(renderer, stage, true, false);
    renderer.set_titlebar(stage.top(), stage.px(78.0));
    renderer.set_sidebar(&tabs(5), 1, Some(2), look(stage, 200.0, 1.0, true));
    renderer.set_sidebar_card(
        Some(&full_card(TabStatus::Running)),
        stage.px(200.0),
        stage.px(90.0),
    );
    let typed = "cd crates/flux-";
    let bar_y = height - stage.px(70.0);
    renderer.set_input_bars(&[InputBar {
        origin: [stage.px(460.0), bar_y],
        width: width - stage.px(468.0),
        text: typed.into(),
        cursor: Some((0, typed.chars().count())),
        paint: painted(),
    }]);
    renderer.set_autocomplete_popup(
        &candidates(4),
        2,
        [stage.px(460.0), width - stage.px(468.0)],
        typed.chars().count() + INPUT_PREFIX_COLS,
        bar_y + renderer.cell_metrics().height,
        Some(&detail(
            "crates/flux-renderer/",
            &["Directory · 9 items"],
            Some("rwxr-xr-x"),
        )),
    );
    renderer.set_notice_area(stage.px(200.0), width - stage.px(200.0));
    renderer.set_notice("Close 2 tabs? Press again to confirm", NoticeTone::Warning);
    let history = HistoryPanel {
        x: stage.px(208.0),
        bottom: bar_y,
        width: stage.px(240.0),
        title: "History".into(),
        rows: history_rows(3),
        selected: Some(1),
        hints: key_hints(2),
    };
    renderer.set_history_panel(Some(&history));
}

// ---- scenes of things drawn one after another ----

/// The panel drawn, then drawn again another way: nothing of the
/// first is left, and a panel nearly open has no close button yet.
fn sidebar_again_scenes(camera: &mut Camera) {
    for (name, labels) in [("sidebar-nearly-open", 0.99), ("sidebar-just-open", 0.995)] {
        camera.shot(name, |renderer, stage| {
            let mut entries = tabs(6);
            entries[1].sweep = Some(Sweep::Sliding(0.4));
            entries[2].sweep = Some(Sweep::Filled(0.6));
            entries[2].hint = "⌘⇧99".into();
            renderer.set_sidebar(&entries, 1, Some(2), look(stage, 240.0, labels, true));
        });
    }
    camera.shot("sidebar-then-no-tabs", |renderer, stage| {
        renderer.set_sidebar(&tabs(6), 1, Some(2), look(stage, 240.0, 1.0, true));
        renderer.set_sidebar(&[], 0, None, look(stage, 240.0, 1.0, true));
    });
}

/// The menu and the find bar share a place in the paint order: each
/// takes the other down, and hiding leaves neither.
fn menu_and_find_scenes(camera: &mut Camera) {
    camera.shot("menu-then-find", |renderer, stage| {
        show_menu(renderer, stage, &MENU_CASES[2], None);
        renderer.set_search_bar("needle", Some(2), 9);
    });
    camera.shot("find-then-menu", |renderer, stage| {
        renderer.set_search_bar("needle", Some(2), 9);
        show_menu(renderer, stage, &MENU_CASES[2], None);
    });
    camera.shot("find-then-menu-then-hide", |renderer, stage| {
        renderer.set_search_bar("needle", Some(2), 9);
        show_menu(renderer, stage, &MENU_CASES[2], None);
        renderer.hide_autocomplete_popup();
    });
    camera.shot("detail-lit-off-list", |renderer, stage| {
        let about = detail("plans/", &["Directory"], Some("rwx------"));
        show_menu(renderer, stage, &MENU_CASES[3], Some(&about));
    });
}

/// Rows marked in panels that are not the plain palette: a sheet
/// with a selected row, a palette with headings in two columns; and
/// a panel replaced by another, or hidden.
fn overlay_marked_scenes(camera: &mut Camera) {
    let mut chosen = sheet(2);
    chosen.selected = Some(5);
    let mut headed = palette("s", 0, Some(6));
    headed.sections = sheet_sections();
    headed.columns = 2;
    let mut wide = palette("abc", 4, Some(3));
    wide.min_column_cells = 400;
    for (name, panel, hover) in [
        ("sheet-with-selected", chosen.clone(), None),
        ("sheet-with-selected-hovered", chosen, Some(2)),
        ("palette-headed", headed.clone(), Some(1)),
        ("palette-headed-hover-last", headed, Some(13)),
        ("palette-wider-than-the-window", wide, Some(0)),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_overlay(Some(&panel));
            renderer.set_overlay_hover(hover);
            renderer.set_overlay_hover(hover);
        });
    }
    for (name, after) in [
        ("overlay-replaced", Some(sheet(2))),
        ("overlay-hidden", None),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_overlay(Some(&palette("split", 5, Some(2))));
            renderer.set_overlay_hover(Some(3));
            renderer.set_overlay(after.as_ref());
        });
    }
}

/// Where the panes' grids start, under the titlebar and inside the
/// window's padding.
fn pane_origin(stage: Stage) -> [f32; 2] {
    [stage.px(8.0), stage.px(42.0)]
}

/// The pane that decides the window's own color.
const fn driving(origin: [f32; 2], bottom_anchor: bool) -> PaneView {
    PaneView {
        origin,
        bottom_anchor,
        show_cursor: true,
        drives_clear_color: true,
    }
}

/// The cursor on cells that are drawn in a way of their own: a wide
/// character and the cell after it, selected text, a search match,
/// an empty cell, the row under a block's header, and off the grid.
/// Each as the pane that decides the padding's color (which skips
/// cells of that color) and as one that does not.
fn cursor_on_cell_scenes(camera: &mut Camera) {
    for (name, cursor, how) in [
        ("cursor-on-wide", (4, 15), CursorStyle::Block),
        ("cursor-on-wide-right-half", (5, 15), CursorStyle::Block),
        ("cursor-on-wide-underline", (4, 15), CursorStyle::Underline),
        ("cursor-on-selection", (4, 8), CursorStyle::Block),
        (
            "cursor-on-selection-underline",
            (4, 8),
            CursorStyle::Underline,
        ),
        ("cursor-on-match", (4, 10), CursorStyle::Block),
        ("cursor-on-nul", (2, 13), CursorStyle::Block),
        ("cursor-on-header-row", (3, 0), CursorStyle::Block),
        ("cursor-off-grid", (500, 500), CursorStyle::Block),
    ] {
        for drives in [false, true] {
            let suffix = if drives { "-driving" } else { "" };
            camera.shot(&format!("{name}{suffix}"), |renderer, stage| {
                let mut grid = styled_grid(renderer, stage);
                grid.cursor = Some(cursor);
                grid.sticky_header = (cursor.1 == 0).then(|| sticky("make", false, true));
                renderer.set_cursor(how, true);
                let pane = PaneView {
                    origin: pane_origin(stage),
                    bottom_anchor: drives,
                    show_cursor: true,
                    drives_clear_color: drives,
                };
                renderer.set_pane_grid(1, &grid, pane);
            });
        }
    }
    pane_again_scenes(camera);
}

/// Two panes of which one decides the padding; a header on a grid
/// too narrow for it; a pane drawn again with other cells.
fn pane_again_scenes(camera: &mut Camera) {
    camera.shot("panes-one-driving", |renderer, stage| {
        let grid = styled_grid(renderer, stage);
        let mut left = styled_grid(renderer, stage);
        left.cursor = Some((3, 15));
        renderer.set_pane_grid(1, &left, driving(pane_origin(stage), false));
        let beside = [stage.px(450.0), stage.px(42.0)];
        renderer.set_pane_grid(2, &grid, view(beside, true, true));
    });
    camera.shot("pane-header-on-narrow-grid", |renderer, stage| {
        let mut grid = TerminalGrid::new(3, 4);
        grid.sticky_header = Some(sticky("a long command", true, false));
        renderer.set_pane_grid(1, &grid, view(pane_origin(stage), false, true));
    });
    camera.shot("pane-drawn-again", |renderer, stage| {
        let grid = styled_grid(renderer, stage);
        let pane = view(pane_origin(stage), false, true);
        renderer.set_pane_grid(1, &grid, pane);
        renderer.set_cursor(CursorStyle::Underline, true);
        let mut again = program_grid(renderer, stage);
        again.sticky_header = Some(sticky("x", false, false));
        renderer.set_pane_grid(1, &again, pane);
    });
}

// ---- the padding's color, frame after frame ----

/// Several frames from one renderer: a picture after each step.
struct Film<'c> {
    camera: &'c mut Camera,
    renderer: Renderer,
    name: &'static str,
    frames: usize,
}

impl Film<'_> {
    /// Write the frame on show as `<name>-<nn>`.
    fn snap(&mut self) {
        let name = format!("{}-{:02}", self.name, self.frames);
        self.camera.snap(&name, &mut self.renderer);
        self.frames += 1;
    }

    /// Draw `grid` in the pane that decides the padding's color, as
    /// a full-screen program's, and take a frame.
    fn program(&mut self, grid: &TerminalGrid) {
        let origin = pane_origin(self.camera.stage);
        self.renderer.set_pane_grid(1, grid, driving(origin, false));
        self.snap();
    }

    /// Draw `grid` in that pane as the shell's, and take a frame.
    fn shell(&mut self, grid: &TerminalGrid) {
        let origin = pane_origin(self.camera.stage);
        self.renderer.set_pane_grid(1, grid, driving(origin, true));
        self.snap();
    }
}

/// A program's screen in one background color all round.
fn filled(renderer: &Renderer, stage: Stage, bg: Color) -> TerminalGrid {
    let ink = Color::new(0.9, 0.9, 0.8, 1.0);
    let mut grid = grid_in(renderer, stage, (860.0, 560.0));
    grid.cells.fill(colored(ink, bg, CellFlags::empty()));
    write(
        &mut grid,
        (1, 1),
        "program text",
        colored(ink, bg, CellFlags::empty()),
    );
    grid.cursor = Some((3, 2));
    grid
}

const RED: Color = Color::new(0.30, 0.10, 0.10, 1.0);
const GREEN: Color = Color::new(0.10, 0.30, 0.10, 1.0);
const BLUE: Color = Color::new(0.10, 0.10, 0.40, 1.0);

/// The vote on the padding's color is kept from frame to frame, so
/// one picture cannot show it: this is one renderer, frame by frame.
fn padding_vote_film(camera: &mut Camera) {
    let renderer = camera.renderer(GlyphStyle::Regular);
    let mut film = Film {
        camera,
        renderer,
        name: "vote",
        frames: 0,
    };
    vote_settles(&mut film);
    vote_is_forgotten(&mut film);
    vote_under_the_shell(&mut film);
}

/// The first program frame commits at once; after that a color must
/// win three frames in a row, and hold most of the edge.
fn vote_settles(film: &mut Film<'_>) {
    let stage = film.camera.stage;
    let red = filled(&film.renderer, stage, RED);
    let green = filled(&film.renderer, stage, GREEN);
    for grid in [
        &red, &green, &green, &green, &green, &red, &green, &red, &red, &red,
    ] {
        film.program(grid);
    }
    // No majority: half the edge one color, half another.
    let mut mixed = filled(&film.renderer, stage, RED);
    let blue = colored(Color::new(0.9, 0.9, 0.8, 1.0), BLUE, CellFlags::empty());
    for row in 0..mixed.rows / 2 {
        for col in 0..mixed.cols {
            mixed.set(row, col, blue);
        }
    }
    for _ in 0..4 {
        film.program(&mixed);
    }
}

/// What forgets the vote (the shell's screen, a change of rule, new
/// colors for the window) and what does not (a pane that does not
/// decide the color, the same rule set again).
fn vote_is_forgotten(film: &mut Film<'_>) {
    let stage = film.camera.stage;
    let red = filled(&film.renderer, stage, RED);
    let green = filled(&film.renderer, stage, GREEN);
    let blue = filled(&film.renderer, stage, BLUE);
    // Back to the shell: forgotten, so blue commits at once after.
    film.shell(&red);
    film.program(&blue);
    let other = view([stage.px(300.0), stage.px(200.0)], true, false);
    film.renderer.set_pane_grid(2, &green, other);
    film.snap();
    film.program(&red);
    film.renderer.set_alt_bg_policy(AltBgPolicy::Theme);
    film.program(&red);
    film.renderer.set_alt_bg_policy(AltBgPolicy::Sync);
    film.program(&green);
    film.renderer.set_alt_bg_policy(AltBgPolicy::Sync);
    film.program(&red);
    film.renderer.set_ui_theme(ResolvedTheme::default().ui);
    film.program(&blue);
    film.renderer
        .set_clear_color(ResolvedTheme::default().background);
    film.program(&green);
}

/// The shell scrolled into history with and without a tint, an
/// empty grid, and panes taken away.
fn vote_under_the_shell(film: &mut Film<'_>) {
    let stage = film.camera.stage;
    let mut scrolled = filled(&film.renderer, stage, RED);
    scrolled.display_offset = 5;
    scrolled.history_size = 50;
    film.shell(&scrolled);
    film.renderer
        .set_scrolled_background(Some(Color::new(0.2, 0.2, 0.0, 1.0)));
    film.shell(&scrolled);
    film.program(&TerminalGrid::new(0, 0));
    film.renderer.remove_pane(2);
    film.snap();
    film.renderer.clear_panes();
    film.snap();
}

// ---- pane frames ----

/// The room the panes share and the space it sits in (under the
/// titlebar, the window's padding inside it), and the gap between
/// two panes.
fn pane_room(stage: Stage) -> (Rect, Rect, f32) {
    let (width, height) = stage.window();
    let pad = stage.px(8.0);
    let room = Rect::new(
        pad,
        stage.top() + pad,
        width - pad * 2.0,
        height - stage.top() - pad * 2.0,
    );
    let outer = Rect::new(0.0, stage.top(), width, height - stage.top());
    (room, outer, stage.px(9.0))
}

/// Three panes side by side, and the two gutters between them.
fn three_panes(stage: Stage) -> ([Rect; 3], [Rect; 2]) {
    let (room, _, gap) = pane_room(stage);
    let third = ((room.width - gap * 2.0) / 3.0).floor();
    let pane = |x: f32, width: f32| Rect::new(x, room.y, width, room.height);
    let panes = [
        pane(room.x, third),
        pane(room.x + third + gap, third),
        pane(
            room.x + third * 2.0 + gap * 2.0,
            room.width - third * 2.0 - gap * 2.0,
        ),
    ];
    let gutters = [
        pane(room.x + third, gap),
        pane(room.x + third * 2.0 + gap, gap),
    ];
    (panes, gutters)
}

/// Four panes, two over two, and their gutters: one down the whole
/// room, and one across each half.
fn four_panes(stage: Stage) -> ([Rect; 4], [Rect; 3]) {
    let (room, _, gap) = pane_room(stage);
    let half_w = ((room.width - gap) * 0.5).floor();
    let half_h = ((room.height - gap) * 0.5).floor();
    let right_x = room.x + half_w + gap;
    let right_w = room.width - half_w - gap;
    let low_y = room.y + half_h + gap;
    let low_h = room.height - half_h - gap;
    let panes = [
        Rect::new(room.x, room.y, half_w, half_h),
        Rect::new(right_x, room.y, right_w, half_h),
        Rect::new(room.x, low_y, half_w, low_h),
        Rect::new(right_x, low_y, right_w, low_h),
    ];
    let gutters = [
        Rect::new(room.x + half_w, room.y, gap, room.height),
        Rect::new(room.x, room.y + half_h, half_w, gap),
        Rect::new(right_x, room.y + half_h, right_w, gap),
    ];
    (panes, gutters)
}

/// Three panes with each in focus, and none: a pane with another
/// on both sides has no side on the room's edge but top and bottom.
fn frame_scenes(camera: &mut Camera) {
    for (name, focus) in [
        ("frames-3-focus-left", Some(0)),
        ("frames-3-focus-middle", Some(1)),
        ("frames-3-focus-right", Some(2)),
        ("frames-3-no-focus", None),
    ] {
        camera.shot(name, |renderer, stage| {
            let (room, outer, _) = pane_room(stage);
            let (panes, gutters) = three_panes(stage);
            let focused = focus.map(|at: usize| panes[at]);
            renderer.set_pane_frames(&gutters, focused, room, outer);
        });
    }
    camera.shot("frames-uneven-gutters", |renderer, stage| {
        let (room, outer, _) = pane_room(stage);
        let (panes, gutters) = three_panes(stage);
        let thin = Rect::new(gutters[0].x, gutters[0].y, 4.0, gutters[0].height);
        renderer.set_pane_frames(&[thin, gutters[1]], Some(panes[1]), room, outer);
    });
}

/// A grid of four panes with each in focus: gutters that end at
/// other gutters. The last also with a gutter that lies across
/// first in the list: the first gutter decides the gap the border
/// uses.
fn four_pane_scenes(camera: &mut Camera) {
    for (name, focus, across_first) in [
        ("frames-4-focus-top-left", 0, false),
        ("frames-4-focus-top-right", 1, false),
        ("frames-4-focus-bottom-left", 2, false),
        ("frames-4-focus-bottom-right", 3, false),
        ("frames-4-gutter-across-first", 3, true),
    ] {
        camera.shot(name, |renderer, stage| {
            let (room, outer, _) = pane_room(stage);
            let (panes, mut gutters) = four_panes(stage);
            if across_first {
                gutters.swap(0, 1);
            }
            renderer.set_pane_frames(&gutters, Some(panes[focus]), room, outer);
        });
    }
}

// ---- what cannot be seen in a picture: the places the app's
// pointer handling asks the renderer for ----

/// FNV-1a: the same on every build.
fn hash_of(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// What `at` says at points all over the window (every four points
/// of layout each way), as a hash and a count of the changes along
/// the rows.
fn swept(stage: Stage, at: impl Fn(f32, f32) -> String) -> String {
    let (width, height) = stage.window();
    let step = stage.px(4.0);
    let along = |end: f32| {
        (0..)
            .map(move |n: usize| 0.25 + num::f32_from_usize(n) * step)
            .take_while(move |at| *at < end)
    };
    let mut all = String::new();
    let mut changes = 0_usize;
    for y in along(height) {
        let mut last = String::new();
        for x in along(width) {
            let here = at(x, y);
            if here != last {
                changes += 1;
                write!(all, "{x},{y}:{here};").unwrap();
                last = here;
            }
        }
    }
    format!("{:016x} changes={changes}", hash_of(&all))
}

/// Everything the renderer says about where things are, for every
/// kind of screen, as lines of text.
fn places_text(camera: &Camera) -> String {
    let mut out = String::new();
    places_of_measures(&mut out, camera);
    places_of_menus(&mut out, camera);
    places_of_lists(&mut out, camera);
    places_of_pages(&mut out, camera);
    places_of_overlays(&mut out, camera);
    out
}

/// The sizes the app lays the window out by.
fn places_of_measures(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    let renderer = camera.renderer(GlyphStyle::Regular);
    writeln!(out, "history_measures {:?}", renderer.history_measures()).unwrap();
    writeln!(out, "rail {:?}", renderer.sidebar_rail_width()).unwrap();
    let (entry, top_pad) = (renderer.sidebar_entry_height(), renderer.sidebar_top_pad());
    writeln!(out, "entry {entry:?} top_pad {top_pad:?}").unwrap();
    for width in [0.0, 30.0, 96.0, 240.0, 400.5] {
        for index in [0, 1, 7, 40] {
            let rect = renderer.sidebar_close_rect(index, stage.px(width), stage.top());
            writeln!(out, "close {width} {index} {rect:?}").unwrap();
        }
    }
    let fits: Vec<usize> = (0..200)
        .map(|n| renderer.autocomplete_fit(num::f32_from_usize(n) * 7.3 - 20.0))
        .collect();
    writeln!(out, "fit {fits:?}").unwrap();
    for (query, footer) in [(false, false), (false, true), (true, false), (true, true)] {
        let lines = renderer.overlay_body_capacity(query, footer);
        writeln!(out, "body {query} {footer} {lines}").unwrap();
    }
    for height in [0.0, 50.0, 120.0, 333.3, 640.0, 5000.0] {
        let area = Rect::new(0.0, stage.top(), 800.0, height);
        let rows = renderer.page_rows_that_fit(area);
        writeln!(out, "page_fit {height} {rows}").unwrap();
    }
}

/// Where the menu on `renderer` is, and which row is at each point.
fn menu_places(out: &mut String, renderer: &Renderer, stage: Stage, tag: &str) {
    let rect = renderer.autocomplete_rect();
    let rows = renderer.autocomplete_rows();
    let card = renderer.autocomplete_detail_rect();
    writeln!(
        out,
        "menu {tag} rect={rect:?} rows={rows:?} detail={card:?}"
    )
    .unwrap();
    let row_at = swept(stage, |x, y| {
        format!("{:?}", renderer.autocomplete_row_at(x, y))
    });
    writeln!(out, "menu {tag} row_at {row_at}").unwrap();
}

/// Every menu of the scenes; and for each with a card, each way the
/// menu goes away, which must forget all of it.
fn places_of_menus(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    for case in MENU_CASES {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        show_menu(&mut renderer, stage, &case, None);
        menu_places(out, &renderer, stage, case.name);
    }
    for (name, case, about) in detail_cases() {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let menu = &MENU_CASES[case];
        show_menu(&mut renderer, stage, menu, Some(&about));
        menu_places(out, &renderer, stage, name);
        renderer.set_search_bar("q", None, 0);
        menu_places(out, &renderer, stage, "after-find");
        show_menu(&mut renderer, stage, menu, Some(&about));
        renderer.hide_autocomplete_popup();
        menu_places(out, &renderer, stage, "after-hide");
        show_menu(&mut renderer, stage, menu, Some(&about));
        renderer.set_autocomplete_popup(&[], 0, [0.0, 400.0], 3, 300.0, Some(&about));
        menu_places(out, &renderer, stage, "after-empty");
        show_menu(&mut renderer, stage, menu, Some(&about));
        show_menu(&mut renderer, stage, &MENU_CASES[9], Some(&about));
        menu_places(out, &renderer, stage, "after-too-narrow");
        show_menu(&mut renderer, stage, menu, Some(&about));
        show_menu(&mut renderer, stage, menu, None);
        menu_places(out, &renderer, stage, "after-no-detail");
    }
}

/// The history panel's rows, the card's box, and how far a pane's
/// rows are shifted: shown, then taken down.
fn places_of_lists(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    let (_, height) = stage.window();
    for case in HISTORY_CASES {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let panel = HistoryPanel {
            x: stage.px(case.span.0),
            bottom: height - stage.px(60.0),
            width: stage.px(case.span.1),
            title: "History".into(),
            rows: history_rows(case.rows),
            selected: case.selected,
            hints: key_hints(case.hints),
        };
        renderer.set_history_panel(Some(&panel));
        let (rows, rect) = (renderer.history_rows(), renderer.history_panel_rect());
        writeln!(out, "history {} rows={rows:?} rect={rect:?}", case.name).unwrap();
        renderer.set_history_panel(None);
        let (rows, rect) = (renderer.history_rows(), renderer.history_panel_rect());
        writeln!(out, "history gone rows={rows:?} rect={rect:?}").unwrap();
    }
    for (name, card, left, top) in card_cases() {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        renderer.set_sidebar_card(Some(&card), stage.px(left), stage.px(top));
        writeln!(out, "card {name} {:?}", renderer.sidebar_card_rect()).unwrap();
        renderer.set_sidebar_card(None, 0.0, 0.0);
        writeln!(out, "card gone {:?}", renderer.sidebar_card_rect()).unwrap();
    }
    for case in CURSOR_CASES {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let mut grid = styled_grid(&renderer, stage);
        grid.cursor = case.cursor;
        let pane = view(pane_origin(stage), case.pane.0, case.pane.1);
        renderer.set_pane_grid(7, &grid, pane);
        let shift = renderer.pane_y_shift_rows(7);
        writeln!(out, "shift {} {shift}", case.name).unwrap();
    }
}

/// What of each page every point is over, where each pressable
/// thing's middle is, and that a page drawn twice or taken down
/// leaves nothing behind.
fn places_of_pages(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    for (name, view, left) in [
        ("top", page(control_rows(), Some(1), 0), 0.0),
        ("scrolled", page(control_rows(), Some(4), 3), 0.0),
        ("past-end", page(control_rows(), Some(0), 30), 0.0),
        ("none", page(Vec::new(), None, 0), 0.0),
        ("beside", page(control_rows(), Some(0), 0), 240.5),
        ("narrow", page(control_rows(), Some(2), 1), 520.0),
    ] {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let area = page_area(stage, left);
        renderer.set_page(Some(&view), area, None);
        let hits = swept(stage, |x, y| format!("{:?}", renderer.page_hit(x, y)));
        writeln!(out, "page {name} hits {hits}").unwrap();
        page_centers(out, &renderer, name);
        renderer.set_page(Some(&view), area, Some(PageHit::Page));
        let again = swept(stage, |x, y| format!("{:?}", renderer.page_hit(x, y)));
        writeln!(out, "page {name} again {again}").unwrap();
        renderer.set_page(None, area, None);
        let gone = swept(stage, |x, y| format!("{:?}", renderer.page_hit(x, y)));
        writeln!(out, "page {name} gone {gone}").unwrap();
    }
}

/// The middle of every part of every row, and of every section.
fn page_centers(out: &mut String, renderer: &Renderer, name: &str) {
    for row in 0..12 {
        for part in [
            RowPart::Body,
            RowPart::Control,
            RowPart::Less,
            RowPart::More,
        ] {
            let hit = PageHit::Row(row, part);
            let center = renderer.page_center_of(hit);
            writeln!(out, "page {name} {hit:?} {center:?}").unwrap();
        }
    }
    for section in 0..6 {
        let hit = PageHit::Section(section);
        let center = renderer.page_center_of(hit);
        writeln!(out, "page {name} {hit:?} {center:?}").unwrap();
    }
}

/// What of each overlay every point is over, where each row's
/// middle is, what moving the pointer changes, and that a hidden
/// overlay is forgotten.
fn places_of_overlays(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    let mut headed = palette("s", 0, Some(6));
    headed.sections = sheet_sections();
    headed.columns = 2;
    for (name, panel) in [
        ("sheet1", sheet(1)),
        ("sheet2", sheet(2)),
        ("sheet4", sheet(4)),
        ("sheet0", sheet(0)),
        ("palette", palette("split", 5, Some(2))),
        ("palette-many", palette("a", 60, Some(2))),
        ("palette-none", palette("zzz", 0, None)),
        ("palette-headed", headed),
    ] {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        renderer.set_overlay(Some(&panel));
        let hits = swept(stage, |x, y| format!("{:?}", renderer.overlay_hit(x, y)));
        writeln!(out, "overlay {name} hits {hits}").unwrap();
        for row in 0..16 {
            let center = renderer.overlay_row_center(row);
            writeln!(out, "overlay {name} {row} {center:?}").unwrap();
        }
        let changed: Vec<bool> = [Some(1), Some(1), None, Some(40), Some(2)]
            .into_iter()
            .map(|row| renderer.set_overlay_hover(row))
            .collect();
        let (hover, selected) = (renderer.overlay_hover(), renderer.overlay_selected());
        writeln!(
            out,
            "overlay {name} hover {changed:?} {hover:?} {selected:?}"
        )
        .unwrap();
        renderer.set_overlay(None);
        let hit = renderer.overlay_hit(450.0, 300.0);
        let (hover, selected) = (renderer.overlay_hover(), renderer.overlay_selected());
        writeln!(out, "overlay {name} gone {hit:?} {hover:?} {selected:?}").unwrap();
    }
}
