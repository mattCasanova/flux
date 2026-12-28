// Draws the settings page as three PNGs in the folder named: its first
// section at rest, the same with a row in focus, the pointer on a button
// and a number being typed, and its second section. No window, and
// nothing of the person's is read: the values are the settings file's
// defaults.
//
//     cargo run -p flux-views --example settings -- target/pictures

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use flux_config::Config;
use flux_drawlist::DrawList;
use flux_math::num::whole_pixels;
use flux_math::{Padding, PixelSize, Point, Rect, Scale};
use flux_mux::{PaneId, Tab};
use flux_paneframe::PaneFrame;
use flux_renderer::Renderer;
use flux_settings::{Has, Part, Place, Row, rows};
use flux_testscene::{TERMINAL, TERMINAL_FONT, default_theme, given};
use flux_theme::Themes;
use flux_views::{
    BoxMenu, BoxShown, Context, FootSays, Frames, Hit, MainArea, PageHit, PageShown, Root, RowSays,
    Sidebar, SidebarForm, TerminalStyle, TextField, View as _,
};

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 640.0);
const SCALE: Scale = Scale(2.0);
const BUTTONS_WIDTH: f32 = 78.0;
const SIDEBAR_WIDTH: f32 = 230.0;
const FILE: &str = "/Users/someone/.config/flux/config.toml";
// On the "more" of the first row's stepper.
const ON_MORE: Point = Point::new(957.0, 130.0);
const ROWS_IN_VIEW: usize = 8;
const TYPED_IN: usize = 2;
const TYPED: &str = "1.35";

// Whoever keeps the panes, with the page in every one.
#[derive(Debug)]
struct Kept {
    place: Place,
    rows: Vec<Row>,
    typing: Option<(usize, TextField)>,
}

// A window on the settings file's defaults, with every built-in theme to
// pick from.
fn has() -> Has {
    Has {
        config: Config::default(),
        theme: default_theme(),
        themes: Themes::built_in().listed().into(),
        fonts: std::sync::Arc::default(),
    }
}

impl Kept {
    fn at(place: Place) -> Self {
        Self {
            place,
            rows: rows(place.section(), &has()),
            typing: None,
        }
    }
}

impl Frames for Kept {
    fn frame(&self, _: PaneId) -> Option<&PaneFrame> {
        None
    }

    fn input_box(&self, _: PaneId) -> Option<BoxShown<'_>> {
        None
    }

    fn menu(&self, _: PaneId) -> Option<BoxMenu<'_>> {
        None
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    fn row(&self, _: &Tab) -> RowSays {
        RowSays::default()
    }

    fn foot(&self, _: PaneId) -> FootSays {
        FootSays::default()
    }

    fn page(&self, _: PaneId) -> Option<PageShown<'_>> {
        Some(PageShown {
            place: self.place,
            rows: &self.rows,
            typing: self.typing.as_ref().map(|(row, field)| (*row, field)),
            file: Some(Path::new(FILE)),
            list: None,
        })
    }
}

fn at_rest() -> (Kept, Option<Point>) {
    (Kept::at(Place::default()), None)
}

fn in_use() -> (Kept, Option<Point>) {
    let mut place = Place::default();
    place.focus_down(1, ROWS_IN_VIEW);
    place.focus_down(TYPED_IN, ROWS_IN_VIEW);
    let mut field = TextField::bare("", Hit::Page(PageHit::Row(TYPED_IN, Part::Control)));
    let _focused = field.focus();
    let _went_in = field.insert(TYPED);
    let kept = Kept {
        typing: Some((TYPED_IN, field)),
        ..Kept::at(place)
    };
    (kept, Some(ON_MORE))
}

fn second_section() -> (Kept, Option<Point>) {
    let mut place = Place::default();
    place.next_section();
    (Kept::at(place), None)
}

fn main() -> ExitCode {
    let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) else {
        say("usage: cargo run -p flux-views --example settings -- <folder>");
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
    let sidebar = Sidebar::new(SidebarForm::Full, SIDEBAR_WIDTH);
    let root = Root {
        sidebar: &sidebar,
        main_area: &main_area,
        window_buttons_width: BUTTONS_WIDTH,
        foot_is: flux_views::FootIs::Shown(flux_views::FootLook::Colorful),
        zoom: 1.0,
    };
    let given = given();
    let pictures = [
        ("settings.png", at_rest()),
        ("settings-in-use.png", in_use()),
        ("settings-sidebar.png", second_section()),
    ];
    for (name, (kept, pointer)) in pictures {
        let mut list = DrawList::new();
        let context = Context {
            theme: &given.theme,
            now: Instant::now(),
            pointer,
            keymap: &given.keymap,
            text: &renderer,
            tabs: &given.tabs,
            home: given.home.as_deref(),
            frames: &kept,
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

#[expect(
    clippy::print_stderr,
    reason = "a command-line tool reports on the terminal it was run from"
)]
fn say(message: &str) {
    eprintln!("{message}");
}
