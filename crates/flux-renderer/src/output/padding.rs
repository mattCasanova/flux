//! The color of the window's padding: the theme's, a scrolled view's
//! tint, or, under a full-screen program, the color most of the
//! grid's edge has, voted on frame by frame.

use crate::renderer::{AltBgPolicy, Renderer};
use flux_types::{Color, TerminalGrid, num};

/// Frames a perimeter winner must hold before the padding adopts it —
/// keeps partial repaints (clear-then-redraw) from flickering the frame.
const ALT_BG_STABLE_FRAMES: u32 = 3;

/// The vote on the padding's color under a full-screen program: the
/// perimeter color winning now (quantized), how many frames in a row
/// it has won, and the color the padding has been given. A new color
/// is only committed after a stable streak, so partial repaints
/// cannot flicker the frame. Nothing committed: no stable majority
/// yet, and the theme's background is used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PaddingVote {
    candidate: Option<[u8; 4]>,
    streak: u32,
    committed: Option<Color>,
}

impl PaddingVote {
    /// No vote yet: the next full-screen program starts a new one.
    pub(crate) const fn new() -> Self {
        Self {
            candidate: None,
            streak: 0,
            committed: None,
        }
    }
}

fn quantize(color: Color) -> [u8; 4] {
    [
        num::u8_from_f32(color.r * 255.0),
        num::u8_from_f32(color.g * 255.0),
        num::u8_from_f32(color.b * 255.0),
        num::u8_from_f32(color.a * 255.0),
    ]
}

impl Renderer {
    /// The window's padding color, as the pane that decides it has
    /// it:
    /// - Alt screen (a grid not bottom-anchored): per `alt_bg_policy`
    ///   — the default syncs to the program's background (a majority
    ///   vote over the grid's perimeter, NOT a single-cell sample:
    ///   Claude Code tints individual rows and a corner sample
    ///   flashed the padding) so vim et al fill the window edge to
    ///   edge. Debounced: see [`PaddingVote`].
    /// - Cooked and scrolled into history: the optional `scrolled_bg`
    ///   tint, as a "not at the live tail" cue.
    /// - Otherwise: the user's theme background.
    pub(super) fn padding_color(&mut self, grid: &TerminalGrid, bottom_anchor: bool) -> Color {
        if !bottom_anchor && grid.rows > 0 && grid.cols > 0 {
            return match self.alt_bg_policy {
                AltBgPolicy::Sync => self.debounced_edge_bg(grid),
                AltBgPolicy::Theme => self.clear_color,
                AltBgPolicy::Fixed(color) => color,
            };
        }
        // Leaving (or never on) the alt screen: reset the debounce
        // so the next alt-screen program starts a fresh election.
        self.alt_bg = PaddingVote::new();
        if grid.display_offset > 0
            && let Some(scrolled) = self.scrolled_bg
        {
            scrolled
        } else {
            self.clear_color
        }
    }

    /// Debounced perimeter-majority background for alt-screen padding.
    /// Commits a new color only when it (a) holds a strict majority of
    /// the perimeter and (b) has won for `ALT_BG_STABLE_FRAMES`
    /// consecutive frames — except the very first commit after entering
    /// the alt screen, which is immediate so vim doesn't flash the
    /// theme color on launch. No stable majority → theme background.
    fn debounced_edge_bg(&mut self, grid: &TerminalGrid) -> Color {
        let (winner, votes, total) = dominant_edge_bg_stats(grid);
        let key = quantize(winner);

        let vote = &mut self.alt_bg;
        if vote.candidate == Some(key) {
            vote.streak = vote.streak.saturating_add(1);
        } else {
            vote.candidate = Some(key);
            vote.streak = 1;
        }

        let has_majority = votes * 2 > total;
        let stable = vote.streak >= ALT_BG_STABLE_FRAMES || vote.committed.is_none();
        if has_majority && stable {
            vote.committed = Some(winner);
        }

        // No stable majority yet: the theme's background.
        vote.committed.unwrap_or(self.clear_color)
    }
}

/// The most common cell background along the grid perimeter — what an
/// alt-screen program "means" by its background color, robust against
/// individually tinted rows (statuslines, highlighted entries, Claude
/// Code's prompt rows). The full perimeter (not just top/bottom rows)
/// keeps a single full-width statusline from tying the vote. Returns
/// `(winner, votes_for_winner, total_votes)` so callers can require a
/// strict majority.
fn dominant_edge_bg_stats(grid: &TerminalGrid) -> (Color, usize, usize) {
    let mut counts: std::collections::HashMap<[u8; 4], (usize, Color)> =
        std::collections::HashMap::new();
    let mut total = 0usize;
    let mut tally = |bg: Color| {
        counts.entry(quantize(bg)).or_insert((0, bg)).0 += 1;
        total += 1;
    };

    let last_row = grid.rows - 1;
    let last_col = grid.cols - 1;
    for col in 0..grid.cols {
        tally(grid.get(0, col).bg);
        if last_row > 0 {
            tally(grid.get(last_row, col).bg);
        }
    }
    // Side columns, excluding the corners already counted above.
    for row in 1..last_row.max(1) {
        tally(grid.get(row, 0).bg);
        if last_col > 0 {
            tally(grid.get(row, last_col).bg);
        }
    }

    // Two colors with the same votes: the one with the greater key
    // wins, so the answer is the same at every frame. (Neither has
    // a majority, but the winner's run of frames is counted by
    // `debounced_edge_bg`, and a hash map's own order would break
    // that run at random.)
    counts
        .into_iter()
        .max_by_key(|(key, (count, _))| (*count, *key))
        .map_or_else(
            || (Color::new(0.0, 0.0, 0.0, 1.0), 0, total.max(1)),
            |(_, (votes, color))| (color, votes, total),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_types::CellData;

    fn grid_with_bgs(rows: usize, cols: usize, default: Color) -> TerminalGrid {
        let mut grid = TerminalGrid::new(cols, rows);
        for r in 0..rows {
            for c in 0..cols {
                grid.set(
                    r,
                    c,
                    CellData {
                        bg: default,
                        ..CellData::default()
                    },
                );
            }
        }
        grid
    }

    /// Half the edge one color and half another: the same one is
    /// named each time. (Each call counts in a hash map with a seed
    /// of its own, so a winner taken from the map's order changes.)
    #[test]
    fn a_tied_vote_names_the_same_color_every_time() {
        let dark = Color::new(0.1, 0.2, 0.3, 1.0);
        let light = Color::new(0.4, 0.3, 0.2, 1.0);
        let mut grid = grid_with_bgs(2, 40, dark);
        for c in 0..40 {
            let cell = CellData {
                bg: light,
                ..CellData::default()
            };
            grid.set(1, c, cell);
        }
        for run in 0..64 {
            assert_eq!(dominant_edge_bg_stats(&grid), (light, 40, 80), "run {run}");
        }
    }

    #[test]
    fn uniform_background_wins_with_full_majority() {
        let bg = Color::new(0.1, 0.2, 0.3, 1.0);
        let grid = grid_with_bgs(24, 80, bg);
        let (winner, votes, total) = dominant_edge_bg_stats(&grid);
        assert_eq!(winner, bg);
        assert_eq!(votes, total);
    }

    #[test]
    fn single_tinted_corner_does_not_flip_the_padding() {
        let bg = Color::new(0.1, 0.2, 0.3, 1.0);
        let tint = Color::new(0.4, 0.3, 0.2, 1.0);
        let mut grid = grid_with_bgs(24, 80, bg);
        // A tinted element scrolled into the top-left corner (the old
        // single-cell sample would have adopted it).
        for c in 0..10 {
            grid.set(
                0,
                c,
                CellData {
                    bg: tint,
                    ..CellData::default()
                },
            );
        }
        let (winner, votes, total) = dominant_edge_bg_stats(&grid);
        assert_eq!(winner, bg);
        assert!(votes * 2 > total, "true background holds a majority");
    }

    #[test]
    fn statusline_bottom_row_does_not_outvote_normal_bg() {
        let bg = Color::new(0.1, 0.2, 0.3, 1.0);
        let status = Color::new(0.5, 0.5, 0.5, 1.0);
        let mut grid = grid_with_bgs(24, 80, bg);
        // vim-style full-width statusline on the bottom row: 80 status
        // cells vs 80 top-row cells + 44 side-column cells of Normal —
        // Normal must win decisively.
        for c in 0..80 {
            grid.set(
                23,
                c,
                CellData {
                    bg: status,
                    ..CellData::default()
                },
            );
        }
        let (winner, votes, total) = dominant_edge_bg_stats(&grid);
        assert_eq!(winner, bg);
        assert!(votes * 2 > total);
    }

    #[test]
    fn even_split_has_no_majority() {
        let a = Color::new(0.1, 0.2, 0.3, 1.0);
        let b = Color::new(0.5, 0.5, 0.5, 1.0);
        // Two-row grid: top row all `a`, bottom row all `b` — a 50/50
        // perimeter (sides contribute nothing on a 2-row grid). Neither
        // color may claim a strict majority, so the debounce falls back
        // to the theme background.
        let mut grid = grid_with_bgs(2, 40, a);
        for c in 0..40 {
            grid.set(
                1,
                c,
                CellData {
                    bg: b,
                    ..CellData::default()
                },
            );
        }
        let (_, votes, total) = dominant_edge_bg_stats(&grid);
        assert!(votes * 2 <= total, "no strict majority on an even split");
    }
}
