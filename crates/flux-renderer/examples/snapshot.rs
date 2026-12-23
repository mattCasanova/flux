// Draws a fixed scene with no window and writes it as a PNG, so a
// change to drawing can be looked at, by a person or an agent, without
// running the app or recording the screen:
//
//     cargo run -p flux-renderer --example snapshot -- /tmp/flux.png

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Outline, Text};
use flux_font::{CellSize, Face, Font, Measure as _, Slant, TerminalFace, Weight};
use flux_math::{PixelSize, Point, Rect, Scale};
use flux_renderer::Renderer;

// At scale 1, so the picture's pixels are the scene's points.
const SIZE: PixelSize = PixelSize {
    width: 800,
    height: 500,
};
const BACKGROUND: Color = Color::WHITE;
const SIDEBAR: Color = Color::new(0.16, 0.17, 0.21, 1.0);
const TAB: Color = Color::new(0.26, 0.28, 0.34, 1.0);
const SELECTED_TAB: Color = Color::new(0.2, 0.5, 1.0, 1.0);
const PANE: Color = Color::new(0.93, 0.94, 0.96, 1.0);
const OVERLAY: Color = Color::new(1.0, 0.45, 0.2, 0.6);
const LABEL: Color = Color::new(0.93, 0.94, 0.96, 1.0);
const INK: Color = Color::new(0.16, 0.17, 0.21, 1.0);
// The old Flux's mark behind an icon under the pointer.
const WASH: Color = Color::new(0.16, 0.17, 0.21, 0.18);
// The default settings' font; where Menlo is not installed another
// monospace family stands in.
const TERMINAL: TerminalFace<'static> = TerminalFace {
    family: "Menlo",
    line_spacing: 1.2,
};
const TERMINAL_SIZE: f32 = 14.0;
const GRID_LEFT: f32 = 236.0;
const GRID_TOP: f32 = 240.0;
// Each character is placed by its column, never by the one before
// it: where a glyph sits off its band or its tick, the cell is wrong.
const GRID_LINE: &str = "The quick brown fox 0123456789 il1|O0 ┌─┬─┐│├┼┤└┴┘ ╭╮╰╯ █▓▒░ <=>";
// The four looks of the terminal's family are a word each, this many
// columns apart.
const LOOK_COLUMNS: usize = 12;
const EVERY_OTHER_COLUMN: Color = Color::new(0.2, 0.5, 1.0, 0.12);
const TICK: Color = Color::new(0.9, 0.2, 0.2, 1.0);

fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        say("usage: cargo run -p flux-renderer --example snapshot -- <file.png>");
        return ExitCode::FAILURE;
    };
    match snapshot(&path) {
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
            say(&format!("no snapshot: {}", links.join(": ")));
            ExitCode::FAILURE
        }
    }
}

fn snapshot(path: &Path) -> Result<(), Box<dyn Error>> {
    let mut renderer = Renderer::headless(SIZE, Scale(1.0), TERMINAL)?;
    let cell = renderer.cell(TERMINAL_SIZE);
    say(&format!(
        "a cell is {} by {} points",
        cell.width, cell.height
    ));
    let frame = renderer.capture(BACKGROUND, &scene(cell))?;
    frame.write_png(path)?;
    Ok(())
}

fn scene(cell: CellSize) -> DrawList {
    let mut list = DrawList::new();
    list.rect(Rect::new(0.0, 0.0, 200.0, 500.0), SIDEBAR);
    list.rect(Rect::new(12.0, 16.0, 176.0, 36.0), SELECTED_TAB);
    list.rect(Rect::new(12.0, 60.0, 176.0, 36.0), TAB);
    list.rect(Rect::new(12.0, 104.0, 176.0, 36.0), TAB);
    list.rect(Rect::new(216.0, 16.0, 568.0, 468.0), PANE);
    list.rect(Rect::new(560.0, 300.0, 300.0, 120.0), OVERLAY);
    let tab = Font::ui(15.0, Weight::Semibold);
    for (top, name) in [
        (16.0, "flux"),
        (60.0, "LiquidMetal2D"),
        (104.0, "games ✓ 🎮"),
    ] {
        list.text(label(name, (24.0, top + 9.0), tab, LABEL));
    }
    let body = Font::ui(22.0, Weight::Regular);
    let text = "Text over a pane: the quick brown fox";
    list.text(label(text, (236.0, 40.0), body, INK));
    let small = Font { size: 18.0, ..body };
    list.text(label(
        "and over the overlay too",
        (580.0, 340.0),
        small,
        INK,
    ));
    list.rounded(Rect::new(734.0, 30.0, 36.0, 36.0), 4.0, WASH);
    list.icon(Icon::PanelLeft, Rect::new(740.0, 36.0, 24.0, 24.0), INK);
    list.rounded(Rect::new(236.0, 100.0, 160.0, 60.0), 10.0, SELECTED_TAB);
    let line = Outline {
        width: 1.0,
        color: INK,
    };
    list.outlined(
        Rect::new(416.0, 100.0, 160.0, 60.0),
        10.0,
        BACKGROUND,
        Some(line),
    );
    list.rounded(Rect::new(236.0, 180.0, 120.0, 24.0), 12.0, TAB);
    list.rounded(Rect::new(376.0, 180.0, 24.0, 24.0), 12.0, SELECTED_TAB);
    grid(&mut list, cell);
    list
}

// A band behind every other column and a tick under every tenth,
// both from the cell alone, then each character at its column.
fn grid(list: &mut DrawList, cell: CellSize) {
    let columns = u16::try_from(GRID_LINE.chars().count()).unwrap_or(u16::MAX);
    for column in (0..columns).step_by(2) {
        list.rect(
            Rect::new(
                left_of(column, cell),
                GRID_TOP,
                cell.width,
                2.0 * cell.height,
            ),
            EVERY_OTHER_COLUMN,
        );
    }
    for column in (0..=columns).step_by(10) {
        list.rect(
            Rect::new(
                left_of(column, cell),
                2.0_f32.mul_add(cell.height, GRID_TOP),
                1.0,
                6.0,
            ),
            TICK,
        );
    }
    let regular = Font {
        face: Face::Mono,
        size: TERMINAL_SIZE,
        weight: Weight::Regular,
        slant: Slant::Upright,
    };
    let bold = Font {
        weight: Weight::Bold,
        ..regular
    };
    let italic = Font {
        slant: Slant::Italic,
        ..regular
    };
    let bold_italic = Font {
        slant: Slant::Italic,
        ..bold
    };
    row(list, cell, (0, 0.0), GRID_LINE, regular);
    let looks = [
        ("regular", regular),
        ("bold", bold),
        ("italic", italic),
        ("bold italic", bold_italic),
    ];
    for (first, (word, font)) in (0_u16..).step_by(LOOK_COLUMNS).zip(looks) {
        row(list, cell, (first, cell.height), word, font);
    }
}

fn row(list: &mut DrawList, cell: CellSize, (first, down): (u16, f32), line: &str, font: Font) {
    for (column, character) in (first..).zip(line.chars()) {
        list.text(label(
            &character.to_string(),
            (left_of(column, cell), GRID_TOP + down),
            font,
            INK,
        ));
    }
}

fn left_of(column: u16, cell: CellSize) -> f32 {
    f32::from(column).mul_add(cell.width, GRID_LEFT)
}

fn label(content: &str, (x, y): (f32, f32), font: Font, color: Color) -> Text {
    Text {
        content: content.to_owned(),
        origin: Point::new(x, y),
        font,
        color,
    }
}

#[expect(
    clippy::print_stderr,
    reason = "a command-line tool reports on the terminal it was run from"
)]
fn say(message: &str) {
    eprintln!("{message}");
}
