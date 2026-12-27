// Draws a rail closed, half open and open, over a pane full of text
// and with titles longer than the sidebar is wide, as three PNGs in
// the folder named. The `picture` example draws the app itself, but
// there every tab is called `~`. No window, and nothing of the
// person's is read.
//
//     cargo run -p flux-views --example rail -- target/pictures

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use flux_cells::Row;
use flux_drawlist::DrawList;
use flux_font::{CellSize, Measure as _};
use flux_math::num::whole_pixels;
use flux_math::{GridSize, Padding, PixelSize, Point, Rect, Scale};
use flux_mux::Tab;
use flux_paneframe::PaneFrame;
use flux_renderer::Renderer;
use flux_testscene::{Given, HOME, TERMINAL, TERMINAL_FONT, given_tabs};
use flux_views::{
    Context, MainArea, PaneSize, Root, Sidebar, SidebarForm, TerminalStyle, View as _,
};

const WINDOW: Rect = Rect::new(0.0, 0.0, 800.0, 400.0);
const SCALE: Scale = Scale(2.0);
const BUTTONS_WIDTH: f32 = 78.0;
const SIDEBAR_WIDTH: f32 = 230.0;
const FOLDER: &str = "a-folder-with-a-name-longer-than-the-sidebar-is-wide";
const ON_THE_THIRD_TAB: Point = Point::new(24.0, 185.0);
const TEXT: &str = "the quick brown fox jumps over the lazy dog, and then does it all again; ";
// How long after the pointer came onto the rail each is drawn: it
// sets off fast, and is half open a fifth of the way through its
// time.
const PICTURES: [(&str, Duration); 3] = [
    ("rail.png", Duration::ZERO),
    ("rail-half.png", Duration::from_millis(35)),
    ("rail-open.png", Duration::from_millis(170)),
];

fn main() -> ExitCode {
    let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) else {
        say("usage: cargo run -p flux-views --example rail -- <folder>");
        return ExitCode::FAILURE;
    };
    match draw(&folder) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say(&format!("no picture: {error}"));
            ExitCode::FAILURE
        }
    }
}

fn draw(folder: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let pixels = PixelSize {
        width: whole_pixels(SCALE.pixels(WINDOW.size.width)),
        height: whole_pixels(SCALE.pixels(WINDOW.size.height)),
    };
    let mut renderer = Renderer::headless(pixels, SCALE, TERMINAL)?;
    let main_area = MainArea::new(Padding::new(10.0, 10.0));
    let t0 = Instant::now();
    let mut sidebar = Sidebar::new(SidebarForm::Rail, SIDEBAR_WIDTH);
    let _set_off = sidebar.aim(true, t0);
    let root = Root {
        sidebar: &sidebar,
        main_area: &main_area,
        window_buttons_width: BUTTONS_WIDTH,
        foot_is: flux_views::FootIs::Off,
        zoom: 1.0,
    };
    let given = full_of_text(root, renderer.cell(TERMINAL_FONT.size));
    for (name, after) in PICTURES {
        let mut list = DrawList::new();
        let context = Context {
            theme: &given.theme,
            now: t0 + after,
            pointer: Some(ON_THE_THIRD_TAB),
            keymap: &given.keymap,
            text: &renderer,
            tabs: &given.tabs,
            home: given.home.as_deref(),
            frames: &given.frames,
            terminal: TerminalStyle::new(TERMINAL_FONT),
            has_keyboard: None,
            cursor_is_on: true,
            notice: None,
            over: None,
        };
        root.draw(WINDOW, context, &mut list);
        let path = folder.join(name);
        renderer
            .capture(given.theme.background, &list)?
            .write_png(&path)?;
        say(&format!("wrote {}", path.display()));
    }
    Ok(())
}

// Three tabs in one folder, the second in front, its pane's every
// cell written on.
fn full_of_text(root: Root<'_>, cell: CellSize) -> Given {
    let mut given = given_tabs(1, 0);
    given.tabs = flux_mux::Mux::new(Some(Path::new(HOME).join(FOLDER)));
    for _ in 0..2_u8 {
        if let Err(full) = given.tabs.new_tab() {
            say(&format!("one tab fewer: {full}"));
        }
    }
    given.tabs.select_tab(1);
    let sizes = given
        .tabs
        .current_tab()
        .map_or_default(|tab: &Tab| MainArea::pane_sizes(tab, root.panes_room(WINDOW), cell));
    for PaneSize { pane, grid, .. } in sizes {
        given.frames.insert(pane, written(grid));
    }
    given
}

fn written(size: GridSize) -> PaneFrame {
    let line = |row: u16| {
        let text: String = TEXT
            .chars()
            .cycle()
            .skip(usize::from(row) * 7)
            .take(usize::from(size.columns))
            .collect();
        Row::from(text.as_str())
    };
    PaneFrame::new(size, (0..size.rows).map(line).collect())
}

#[expect(
    clippy::print_stderr,
    reason = "a command-line tool reports on the terminal it was run from"
)]
fn say(message: &str) {
    eprintln!("{message}");
}
