//! Scenes of pane grids: styled text, cursors, sticky headers, and the
//! padding's color.

use crate::stage::{Camera, Stage};
use flux_renderer::{AltBgPolicy, CursorStyle, GlyphStyle, PaneView, Renderer};
use flux_types::{CellData, CellFlags, Color, Gap, ResolvedTheme, StickyHeader, TerminalGrid, num};

/// A grid filling `area` (in points), every cell blank in the
/// theme's colors.
pub(super) fn grid_in(renderer: &Renderer, stage: Stage, area: (f32, f32)) -> TerminalGrid {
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
pub(super) fn write(grid: &mut TerminalGrid, at: (usize, usize), text: &str, like: CellData) {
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

/// Write `text` from (`row`, `col`) as wide characters, each over two
/// cells: the first holds the character, the second is its spacer,
/// blank in the same colors.
pub(super) fn write_wide(grid: &mut TerminalGrid, at: (usize, usize), text: &str, like: CellData) {
    let (row, col) = at;
    let wide = CellData {
        flags: like.flags | CellFlags::WIDE_CHAR,
        ..like
    };
    for (index, character) in text.chars().enumerate() {
        let first = col + index * 2;
        if first + 1 >= grid.cols {
            break;
        }
        let spacer = CellData {
            flags: like.flags | CellFlags::WIDE_SPACER,
            ..like
        };
        write(grid, (row, first), &character.to_string(), wide);
        write(grid, (row, first + 1), " ", spacer);
    }
}

/// A cell in the theme's colors with these flags.
pub(super) fn cell(flags: CellFlags) -> CellData {
    let theme = ResolvedTheme::default();
    CellData {
        character: ' ',
        fg: theme.foreground,
        bg: theme.background,
        flags,
    }
}

pub(super) const fn colored(fg: Color, bg: Color, flags: CellFlags) -> CellData {
    CellData {
        character: ' ',
        fg,
        bg,
        flags,
    }
}

/// Lay `grid` out as the terminal does a short screen at the tail:
/// the band over all its rows, so its last row of text, or its
/// cursor's when that is lower, sits at the foot.
pub(super) fn on_the_box(grid: &mut TerminalGrid) {
    let text = (0..grid.rows)
        .rev()
        .find(|&row| (0..grid.cols).any(|col| !matches!(grid.get(row, col).character, ' ' | '\0')));
    let foot = match text.max(grid.cursor.map(|(_, row)| row)) {
        Some(row) => row,
        None => grid.rows - 1,
    };
    grid.gap = Gap {
        at: 0,
        rows: grid.rows - 1 - foot,
    };
}

/// A screen of text in every style, color and width.
pub(super) fn styled_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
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
    write_wide(&mut grid, (15, 2), "日本語漢字", cell(CellFlags::empty()));
    write(
        &mut grid,
        (16, 0),
        &"wraps-to-the-edge ".repeat(20),
        cell(CellFlags::empty()),
    );
    grid
}

/// The headings' colors: the bottom row's in the default theme, the
/// time cyan, a failure red.
pub(super) const HEADINGS: flux_renderer::HeadingLook = flux_renderer::HeadingLook {
    chips: flux_renderer::FooterLook {
        folder: Color::new(0.48, 0.64, 0.97, 1.0),
        branch: Color::new(0.75, 0.79, 0.96, 1.0),
        count: Color::new(0.73, 0.6, 0.97, 1.0),
        added: Color::new(0.45, 0.85, 0.75, 1.0),
        removed: Color::new(0.97, 0.46, 0.56, 1.0),
    },
    time: Color::new(0.49, 0.81, 1.0, 1.0),
    failed: Color::new(0.97, 0.46, 0.56, 1.0),
    line: Color::new(0.61, 0.76, 1.0, 0.5),
    dots: Color::new(0.75, 0.79, 0.96, 1.0),
};

/// No room past a pane's text: a scroll bar hugs its last column.
pub(super) const NO_ROOM: f32 = 0.0;

pub(super) const fn view(stage_origin: [f32; 2], main_screen: bool, show_cursor: bool) -> PaneView {
    PaneView {
        origin: stage_origin,
        main_screen,
        show_cursor,
        drives_clear_color: false,
        headings: HEADINGS,
        edge: NO_ROOM,
    }
}

pub(super) fn sticky(command: &str, failed: bool, running: bool) -> StickyHeader {
    StickyHeader {
        command: command.into(),
        failed,
        running,
        dots: false,
        heading: None,
        lift: 0,
    }
}

pub(crate) fn pane_text_scenes(camera: &mut Camera) {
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
        (
            "pane-header-wide",
            sticky("echo \u{65e5}\u{672c}\u{8a9e} && ls", false, false),
        ),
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

pub(super) struct CursorCase {
    pub(super) name: &'static str,
    /// The cursor's (col, row), and whether the program hid it.
    pub(super) cursor: Option<(usize, usize)>,
    hidden: bool,
    /// How the renderer is told to draw a cursor, and whether it is
    /// in the on half of a blink.
    how: (CursorStyle, bool),
    /// Whether the pane is anchored on its last line, and whether it
    /// shows the cursor.
    pub(super) pane: (bool, bool),
}

pub(super) const CURSOR_CASES: [CursorCase; 9] = [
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

pub(crate) fn pane_cursor_scenes(camera: &mut Camera) {
    for case in CURSOR_CASES {
        camera.shot(case.name, |renderer, stage| {
            let mut grid = styled_grid(renderer, stage);
            grid.cursor = case.cursor;
            grid.cursor_hidden = case.hidden;
            // The shell's screen, its cursor on it: at the tail.
            if case.pane.0 && case.cursor.is_some() {
                on_the_box(&mut grid);
            }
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
        on_the_box(&mut grid);
        renderer.set_pane_grid(1, &grid, view([stage.px(8.0), stage.px(42.0)], true, true));
    });
}

/// A grid a full-screen program painted: its own background all
/// round, a status line along the foot.
pub(super) fn program_grid(renderer: &Renderer, stage: Stage) -> TerminalGrid {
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
pub(crate) fn pane_padding_scenes(camera: &mut Camera) {
    let fixed = AltBgPolicy::Fixed(Color::new(0.3, 0.0, 0.3, 1.0));
    for (name, policy, main_screen, offset) in [
        ("pane-program-sync", AltBgPolicy::Sync, false, 0),
        ("pane-program-theme", AltBgPolicy::Theme, false, 0),
        ("pane-program-fixed", fixed, false, 0),
        ("pane-scrolled", AltBgPolicy::Sync, true, 40),
        ("pane-scrolled-to-the-top", AltBgPolicy::Sync, true, 500),
        ("pane-shell-owns-the-color", AltBgPolicy::Sync, true, 0),
    ] {
        camera.shot(name, |renderer, stage| {
            renderer.set_alt_bg_policy(policy);
            let mut grid = program_grid(renderer, stage);
            grid.display_offset = offset;
            grid.history_size = 200;
            let pane = PaneView {
                origin: [stage.px(8.0), stage.px(42.0)],
                main_screen,
                show_cursor: true,
                drives_clear_color: true,
                headings: HEADINGS,
                edge: num::f32_from_u32(stage.width),
            };
            renderer.set_pane_grid(1, &grid, pane);
        });
    }
}
