//! The padding's color, frame after frame, from one renderer.

use super::in_turn::{driving, pane_origin};
use super::panes::{colored, grid_in, view, write};
use crate::stage::{Camera, Stage};
use flux_renderer::{AltBgPolicy, GlyphStyle, Renderer};
use flux_types::{CellFlags, Color, ResolvedTheme, TerminalGrid};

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
pub(crate) fn padding_vote_film(camera: &mut Camera) {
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
