// How long a frame takes to draw with a line of each kind under
// every cell of a full screen, and with none: what a kind of line
// costs to draw. No window; each frame is drawn and read back, and
// the reading back is in every time alike. It reads a clock, so it
// is an example and no test.
//
//   cargo run -p flux-renderer --example line_time --release

use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use flux_color::Color;
use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Fill, FillKind, LineStyle};
use flux_font::{Measure as _, TerminalFace};
use flux_math::num::whole_pixels;
use flux_math::{PixelSize, Point, Scale};
use flux_renderer::Renderer;

const TERMINAL: TerminalFace<'static> = TerminalFace {
    family: "Menlo",
    line_spacing: 1.2,
};
const TERMINAL_SIZE: f32 = 13.0;
// The grid the reading tests run at, on a screen of two pixels to a
// point.
const COLUMNS: u16 = 118;
const ROWS: u16 = 41;
const SCALE: Scale = Scale(2.0);
const PAPER: Color = Color::new(0.1, 0.1, 0.12, 1.0);
const INK: Color = Color::new(0.9, 0.9, 0.9, 1.0);
const WARM_UP: u32 = 20;
const FRAMES: usize = 400;
const LINE: f32 = 1.0;
const STYLES: [(&str, Option<LineStyle>); 6] = [
    ("no line", None),
    ("solid", Some(LineStyle::Solid)),
    ("double", Some(LineStyle::Double)),
    ("dotted", Some(LineStyle::Dotted)),
    ("dashed", Some(LineStyle::Dashed)),
    ("curly", Some(LineStyle::Curly)),
];

fn main() -> ExitCode {
    match timed() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say(&format!("no times: {error}"));
            ExitCode::FAILURE
        }
    }
}

// A screen of letters, and under each word of ten a line of `style`
// of its own, as an editor marks words and not whole rows.
fn screen(style: Option<LineStyle>) -> DrawList {
    let letters = "the quick brown fox jumps over a lazy dog ";
    let rows = (0..ROWS)
        .map(|row| CellRow {
            row,
            cells: (0..COLUMNS)
                .zip(letters.chars().cycle())
                .filter(|(_, letter)| *letter != ' ')
                .map(|(column, letter)| Cell::new(column, letter, INK))
                .collect(),
        })
        .collect();
    let fills = style.map_or_else(Vec::new, |style| {
        let kind = FillKind::UnderText {
            thickness: LINE,
            style,
        };
        (0..ROWS)
            .flat_map(|row| {
                (0..COLUMNS)
                    .step_by(10)
                    .map(move |from| (row, from..(from + 9).min(COLUMNS)))
            })
            .map(|(row, columns)| Fill::new(row, columns, INK).of_kind(kind).over_text())
            .collect()
    });
    let mut list = DrawList::new();
    list.cell_grid(CellGrid {
        origin: Point::new(0.0, 0.0),
        size: TERMINAL_SIZE,
        rows,
        fills,
    });
    list
}

fn timed() -> Result<(), Box<dyn Error>> {
    let one = PixelSize {
        width: 1,
        height: 1,
    };
    let mut renderer = Renderer::headless(one, SCALE, TERMINAL)?;
    let cell = renderer.cell(TERMINAL_SIZE);
    renderer.resize(PixelSize {
        width: whole_pixels(SCALE.pixels(cell.width * f32::from(COLUMNS))),
        height: whole_pixels(SCALE.pixels(cell.height * f32::from(ROWS))),
    });
    // Each kind in turn, round after round, so a machine that slows
    // for a moment slows every kind alike.
    let lists = STYLES.map(|(name, style)| (name, screen(style)));
    for (_, list) in &lists {
        for _ in 0..WARM_UP {
            renderer.capture(PAPER, list)?;
        }
    }
    let mut times = STYLES.map(|_| Vec::with_capacity(FRAMES));
    for _ in 0..FRAMES {
        for ((_, list), took) in lists.iter().zip(&mut times) {
            let began = Instant::now();
            renderer.capture(PAPER, list)?;
            took.push(began.elapsed());
        }
    }
    for ((name, _), mut took) in lists.iter().zip(times) {
        took.sort_unstable();
        let least = took.first().copied().unwrap_or_default();
        let middle = took.get(took.len() / 2).copied().unwrap_or_default();
        say(&format!(
            "{name:8} least {least:>9.1?}  middle {middle:>9.1?}"
        ));
    }
    Ok(())
}

#[expect(
    clippy::print_stdout,
    reason = "an example run by hand, whose one result is the lines it prints"
)]
fn say(line: &str) {
    println!("{line}");
}
