//! Render a representative Flux window to a PNG, with no display.
//!
//! ```sh
//! cargo run -p flux-renderer --example snapshot -- /tmp/flux.png
//! ```
//!
//! The scene is fixed: titlebar, sidebar with three tabs, two panes
//! split side by side, an input bar in each, and the autocomplete
//! popup over the right pane. It exists so a change to chrome can be
//! looked at — by a person or an agent — without launching the app.

use std::path::PathBuf;

use flux_renderer::{
    CompletionMenu, GlyphStyle, INPUT_PREFIX_COLS, InputBar, MenuSide, PaneView, PopupKind,
    Renderer, SidebarEntry, TabStatus, TerminalFont,
};
use flux_types::{CellData, Color, Rect, ResolvedTheme, Scene, SidebarStrip, TerminalGrid, num};

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 1000;
/// Everything is laid out at 2x, like a Retina window.
const SCALE: f32 = 2.0;

/// The sidebar's tabs: title, second line, and what the dot says.
const TABS: [(&str, &str, TabStatus); 6] = [
    ("flux", "master · ~/src/flux", TabStatus::Idle),
    (
        "pr-pilates",
        "feat/checkout · ~/src/sites",
        TabStatus::Running,
    ),
    ("~", "~", TabStatus::Failed),
    ("blog", "main", TabStatus::Finished),
    ("notes", "", TabStatus::Bell),
    ("api", "claude · main", TabStatus::Waiting),
];

/// Where the window's parts are, in pixels.
struct Layout {
    titlebar_h: f32,
    sidebar_w: f32,
    /// The two panes, and the gutter between them.
    left: Rect,
    right: Rect,
    divider: Rect,
    /// The room the panes share.
    content: Rect,
}

impl Layout {
    fn new() -> Self {
        let titlebar_h = 34.0 * SCALE;
        let sidebar_w = 240.0 * SCALE;
        let pad = 8.0 * SCALE;
        let gutter = 8.0 * SCALE;
        // Content area, split into two panes side by side.
        let content = Rect::new(
            sidebar_w + pad,
            titlebar_h + pad,
            num::f32_from_u32(WIDTH) - sidebar_w - pad * 2.0,
            num::f32_from_u32(HEIGHT) - titlebar_h - pad * 2.0,
        );
        let pane_w = (content.width - gutter) / 2.0;
        Self {
            titlebar_h,
            sidebar_w,
            left: Rect::new(content.x, content.y, pane_w, content.height),
            right: Rect::new(
                content.x + pane_w + gutter,
                content.y,
                pane_w,
                content.height,
            ),
            divider: Rect::new(content.x + pane_w, content.y, gutter, content.height),
            content,
        }
    }
}

fn main() -> anyhow::Result<()> {
    let out = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!("usage: snapshot <out.png>"))?;

    let theme = ResolvedTheme::default();
    let font = TerminalFont {
        family: "Menlo",
        size: 14.0 * SCALE,
        line_height: 1.2,
    };
    let mut renderer = Renderer::new_headless(WIDTH, HEIGHT, font, GlyphStyle::Regular)?;
    renderer.set_clear_color(theme.background);
    renderer.set_ui_theme(theme.ui.clone());

    let layout = Layout::new();
    draw_chrome(&mut renderer, &layout);
    let bars = draw_panes(&mut renderer, &layout, &theme);
    renderer.set_input_bars(&bars);
    // Autocomplete popup above the focused (right) pane's cursor.
    let focused_bar = bars
        .last()
        .ok_or_else(|| anyhow::anyhow!("no input bar was built for the popup to sit above"))?;
    draw_popup(&mut renderer, &layout, focused_bar);

    let frame = renderer.capture()?;
    frame.write_png(&out)?;
    #[expect(
        clippy::print_stdout,
        reason = "the example's own output: the size of the picture and where it went"
    )]
    {
        println!("{}x{} → {}", frame.width, frame.height, out.display());
    }
    Ok(())
}

/// The titlebar, the sidebar with its tabs, and the panes' frames.
fn draw_chrome(renderer: &mut Renderer, layout: &Layout) {
    let pad = 8.0 * SCALE;
    renderer.set_padding(pad, pad);
    renderer.set_ui_scale(SCALE);
    renderer.set_content_top(layout.titlebar_h);
    renderer.set_titlebar(layout.titlebar_h, 78.0 * SCALE);
    let tabs: Vec<SidebarEntry> = TABS
        .iter()
        .enumerate()
        .map(|(at, (title, subtitle, status))| SidebarEntry {
            title: (*title).into(),
            subtitle: (*subtitle).into(),
            status: *status,
            icon: flux_renderer::Icon::SquareTerminal,
            hint: format!("⌘{}", at + 1),
            sweep: None,
        })
        .collect();
    renderer.draw(&Scene {
        sidebar: Some(SidebarStrip {
            list: flux_renderer::SidebarList::of_tabs(tabs),
            focused: 0,
            hovered: Some(1),
            look: flux_renderer::SidebarLook {
                width: layout.sidebar_w,
                top: layout.titlebar_h,
                labels: 1.0,
                floating: false,
                plus_lit: false,
            },
        }),
        ..Scene::default()
    });
    renderer.set_pane_frames(
        &[layout.divider],
        Some(layout.right),
        layout.content,
        layout.content,
    );
}

/// Each pane's grid of text. Says what input bar goes under each:
/// the left pane's first, the focused right pane's last.
fn draw_panes(renderer: &mut Renderer, layout: &Layout, theme: &ResolvedTheme) -> Vec<InputBar> {
    let metrics = renderer.cell_metrics();
    let (cell_w, cell_h) = (metrics.width, metrics.height);
    let bar_rows = 3; // rule + one line + rule
    let mut bars = Vec::new();
    for (id, pane, focused, lines, typed) in [
        (1u64, layout.left, false, LEFT_LINES, "cargo test"),
        (2u64, layout.right, true, RIGHT_LINES, "cd crates/flux-"),
    ] {
        let cols = num::usize_from_f32(pane.width / cell_w);
        let rows = num::usize_from_f32(pane.height / cell_h) - bar_rows;
        let grid = text_grid(cols, rows, lines, theme);
        renderer.set_pane_grid(
            id,
            &grid,
            PaneView {
                origin: [pane.x, pane.y],
                main_screen: true,
                show_cursor: false,
                drives_clear_color: focused,
                headings: flux_renderer::HeadingLook {
                    chips: flux_renderer::FooterLook {
                        folder: theme.ansi[4],
                        branch: theme.foreground,
                        count: theme.ansi[5],
                        added: theme.ansi[2],
                        removed: theme.ansi[1],
                    },
                    time: theme.ansi[6],
                    failed: theme.ansi[1],
                    line: theme.ansi[12],
                    dots: theme.foreground,
                },
                edge: pane.x + pane.width,
            },
        );
        bars.push(InputBar {
            origin: [
                pane.x,
                pane.y + pane.height - num::f32_from_usize(bar_rows) * cell_h,
            ],
            width: pane.width,
            text: typed.into(),
            cursor: focused.then_some((0, typed.chars().count())),
            paint: Vec::new(),
            suggestion: None,
        });
    }
    bars
}

/// The completion menu above the cursor of `bar`, in the right pane.
fn draw_popup(renderer: &mut Renderer, layout: &Layout, bar: &InputBar) {
    let cell_h = renderer.cell_metrics().height;
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &[
            ("flux-app/".into(), PopupKind::Directory),
            ("flux-input/".into(), PopupKind::Directory),
            ("flux-renderer/".into(), PopupKind::Directory),
            ("flux-shell/".into(), PopupKind::Directory),
        ],
        selected: 2,
        pane_x: layout.right.x,
        pane_w: layout.right.width,
        col: bar.text.chars().count() + INPUT_PREFIX_COLS,
        row_y: bar.origin[1] + cell_h,
        side: MenuSide::Above,
        count: None,
        band: (0.0, f32::MAX),
        detail: None,
    });
}

const LEFT_LINES: &[&str] = &[
    "❯ cargo test --workspace",
    "   Compiling flux-app v0.4.1",
    "    Finished `test` profile in 4.21s",
    "test result: ok. 148 passed; 0 failed",
];

const RIGHT_LINES: &[&str] = &[
    "❯ git status --short",
    " M crates/flux-renderer/src/renderer.rs",
    "?? crates/flux-renderer/src/capture.rs",
    "❯ ls crates",
    "flux-app  flux-input  flux-renderer",
    "flux-shell  flux-terminal  flux-types",
];

/// A grid with `lines` at the bottom, the way a live shell leaves it.
fn text_grid(cols: usize, rows: usize, lines: &[&str], theme: &ResolvedTheme) -> TerminalGrid {
    let mut grid = TerminalGrid::new(cols, rows);
    let blank = CellData {
        fg: theme.foreground,
        bg: theme.background,
        ..CellData::default()
    };
    grid.cells.fill(blank);
    let first_row = rows.saturating_sub(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let row = first_row + i;
        let fg: Color = if line.starts_with('❯') {
            theme.ui.accent
        } else {
            theme.foreground
        };
        for (col, character) in line.chars().take(cols).enumerate() {
            grid.set(
                row,
                col,
                CellData {
                    character,
                    fg,
                    ..blank
                },
            );
        }
    }
    grid.cursor = Some((0, rows - 1));
    grid
}
