//! What a pane shows: the grid snapshot handed to the renderer —
//! which rows are in view, the hidden live prompt, block header
//! decoration, the sticky header, and color resolution.

use super::{
    AbsRow, CellData, CellFlags, Color, Dimensions, Scroll, Span, TerminalGrid, TerminalState, num,
    vte,
};

/// What the snapshot should do to the viewport: which live-prompt rows
/// (grid coordinates, inclusive) to hide, and how far to bump the
/// display offset to fill blank rows at the top with recent history.
#[derive(Debug, Clone, Copy)]
pub(super) struct ViewPlan {
    hidden: Option<(i64, i64)>,
    bump: usize,
}

/// Opaque source-over blend; the tint's alpha is the strength.
pub(super) fn blend_cell(bg: Color, tint: Color) -> Color {
    let a = tint.a;
    Color::new(
        tint.r * a + bg.r * (1.0 - a),
        tint.g * a + bg.g * (1.0 - a),
        tint.b * a + bg.b * (1.0 - a),
        1.0,
    )
}

/// Human duration for the block header: sub-second in ms, sub-minute
/// in tenths of a second, else m+s.
pub(super) fn format_duration(d: std::time::Duration) -> String {
    let ms = d.as_millis();
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", d.as_secs_f64())
    } else {
        let secs = d.as_secs();
        format!("{}m{:02}s", secs / 60, secs % 60)
    }
}

/// The bright variant of one of the eight plain colors, however it
/// was asked for (by name, or as a number from 0 to 7). Any other
/// color — already bright, the default foreground, a number above
/// 15, an RGB value — has no bright variant and is returned as is.
const fn brightened(color: vte::ansi::Color) -> vte::ansi::Color {
    use alacritty_terminal::vte::ansi::{Color, NamedColor};
    match color {
        Color::Named(named) => Color::Named(match named {
            NamedColor::Black => NamedColor::BrightBlack,
            NamedColor::Red => NamedColor::BrightRed,
            NamedColor::Green => NamedColor::BrightGreen,
            NamedColor::Yellow => NamedColor::BrightYellow,
            NamedColor::Blue => NamedColor::BrightBlue,
            NamedColor::Magenta => NamedColor::BrightMagenta,
            NamedColor::Cyan => NamedColor::BrightCyan,
            NamedColor::White => NamedColor::BrightWhite,
            other => other,
        }),
        Color::Indexed(index @ 0..=7) => Color::Indexed(index + 8),
        other => other,
    }
}

impl TerminalState {
    /// Snapshot the current terminal grid for rendering.
    ///
    /// With the semantic stream on and the shell waiting at a prompt,
    /// the live prompt rows are pulled off the bottom of the viewport
    /// (see `HiddenPrompt`) and `grid.cursor` reports the row above them
    /// as the bottom-anchor row. Completed spans get their header rows
    /// tinted, the command echo bold, and failed commands a red tint plus
    /// `✘ code` at the right edge. `grid.display_offset` stays the
    /// user's own scroll offset — the hidden-prompt bump is invisible to
    /// scroll logic and only folded into mouse mapping via
    /// `viewport_to_point`.
    pub fn grid_snapshot(&mut self) -> TerminalGrid {
        let user_offset = self.display_offset();
        let plan = self.plan_view();
        self.view_bump = 0;
        if plan.bump > 0 {
            self.term
                .scroll_display(Scroll::Delta(num::i32_from_usize(plan.bump)));
            self.view_bump = self.display_offset() - user_offset;
        }

        let mut grid = self.snapshot_viewport();
        grid.display_offset = user_offset;

        if let Some(id) = self.selected_block
            && !self.tracker.spans().any(|s| s.prompt_start == id)
        {
            self.selected_block = None; // block pruned or cleared away
        }
        if self.blocks_enabled && !self.is_alt_screen() {
            let offset = user_offset + self.view_bump;
            self.decorate_spans(&mut grid, offset);
            if let Some(hidden) = plan.hidden {
                self.blank_hidden_prompt(&mut grid, hidden, offset, user_offset == 0);
            }
        }
        self.flag_search_matches(&mut grid, user_offset + self.view_bump);
        if self.blocks_enabled && !self.is_alt_screen() {
            grid.sticky_header = self.sticky_header(user_offset + self.view_bump);
        }

        if self.view_bump > 0 {
            self.term
                .scroll_display(Scroll::Delta(-num::i32_from_usize(self.view_bump)));
        }
        // A link whose cells were since blanked (the hidden prompt's
        // rows) is no longer on show.
        let cols = self.cols;
        let cells = &grid.cells;
        grid.links.retain(|link| {
            link.cells.iter().all(|&(row, col)| {
                cells
                    .get(row * cols + col)
                    .is_some_and(|cell| cell.flags.contains(CellFlags::UNDERLINE))
            })
        });
        grid
    }

    /// Plain viewport → `TerminalGrid` conversion at alacritty's current
    /// display offset.
    pub(super) fn snapshot_viewport(&self) -> TerminalGrid {
        let content = self.term.renderable_content();
        let mut grid = TerminalGrid::new(self.cols, self.rows);
        // Alacritty's display_iter yields points in GRID coordinates,
        // where scrolled-into-history rows have NEGATIVE line numbers
        // (line 0 is the top of the live screen, -1 the line above it).
        // Viewport row = grid line + display_offset. Getting this wrong
        // renders a scrolled view as blank — regression-tested below.
        let display_offset = num::i32_from_usize(content.display_offset);
        grid.display_offset = content.display_offset;
        grid.history_size = self.term.grid().history_size();

        // Set cursor position (scrolled up, the cursor converts to a row
        // at/below the viewport bottom and is culled by the bounds check).
        let cursor_point = content.cursor.point;
        let cursor_col = cursor_point.column.0;
        let cursor_row = cursor_point.line.0 + display_offset;
        if cursor_col < self.cols && (0..num::i32_from_usize(self.rows)).contains(&cursor_row) {
            grid.cursor = Some((cursor_col, num::usize_from_i32(cursor_row)));
        }
        grid.cursor_hidden = matches!(content.cursor.shape, vte::ansi::CursorShape::Hidden);

        // Selection range in grid coordinates — alacritty resolves the
        // content-anchored selection against the current viewport.
        let selection_range = content.selection;

        // For finding links once the cells are in: each row's
        // characters, whether it runs on into the next, and the cells
        // a program marked as a link itself (OSC 8), with its target.
        let mut text: Vec<Vec<(char, usize)>> = vec![Vec::new(); self.rows];
        let mut runs_on = vec![false; self.rows];
        let mut marked: Vec<((usize, usize), String)> = Vec::new();

        for cell in content.display_iter {
            use alacritty_terminal::term::cell::Flags;
            let col = cell.point.column.0;
            let row_i = cell.point.line.0 + display_offset;
            if row_i < 0 {
                continue;
            }
            let row = num::usize_from_i32(row_i);

            if col >= self.cols || row >= self.rows {
                continue;
            }

            let selected = selection_range.is_some_and(|range| range.contains(cell.point));

            // Bold text in the bright variant of its color, where
            // the theme asks for it and the color has one.
            let bold = cell.flags.contains(Flags::BOLD);
            let fg = if bold && self.theme.bold_is_bright {
                self.convert_color(brightened(cell.fg))
            } else {
                self.convert_color(cell.fg)
            };
            let bg = self.convert_color(cell.bg);
            // Reversed text (SGR 7): the text takes the background's
            // color and the background the text's. Status lines in
            // `less` and `man`, the chosen row of a menu.
            let (fg, bg) = if cell.flags.contains(Flags::INVERSE) {
                (bg, fg)
            } else {
                (fg, bg)
            };

            let mut flags = CellFlags::empty();
            if selected {
                flags |= CellFlags::SELECTION;
            }
            if cell.flags.contains(Flags::BOLD) {
                flags |= CellFlags::BOLD;
            }
            if cell.flags.contains(Flags::ITALIC) {
                flags |= CellFlags::ITALIC;
            }
            if cell.flags.contains(Flags::UNDERLINE) {
                flags |= CellFlags::UNDERLINE;
            }
            if cell.flags.contains(Flags::HIDDEN) {
                flags |= CellFlags::HIDDEN;
            }
            if cell.flags.contains(Flags::DIM_BOLD) {
                flags |= CellFlags::DIM;
            }
            if cell.flags.contains(Flags::WIDE_CHAR) {
                flags |= CellFlags::WIDE_CHAR;
            }

            // The second cell of a wide character holds nothing: left
            // out, so a URL with one in it is not cut there.
            // Both lists have a place for every row on screen, and
            // `row` is one (checked above).
            if !cell.flags.contains(Flags::WIDE_CHAR_SPACER)
                && let Some(chars) = text.get_mut(row)
            {
                chars.push((cell.c, col));
            }
            if let Some(runs_on) = runs_on.get_mut(row) {
                *runs_on |= cell.flags.contains(Flags::WRAPLINE);
            }
            if let Some(link) = cell.hyperlink() {
                marked.push(((row, col), link.uri().to_string()));
            }

            grid.set(
                row,
                col,
                CellData {
                    character: cell.c,
                    fg,
                    bg,
                    flags,
                },
            );
        }

        grid.links = links_in(&text, &runs_on, marked);
        for link in &grid.links {
            for &(row, col) in &link.cells {
                // A link's cells are cells of this grid: they were
                // read off it just above.
                if let Some(cell) = grid.cells.get_mut(row * self.cols + col) {
                    cell.flags |= CellFlags::UNDERLINE;
                }
            }
        }
        grid
    }

    /// Decide what the snapshot shows. With the semantic stream on:
    /// the live prompt's rows are hidden, and blank rows that would sit
    /// above the content (the renderer bottom-anchors on the last
    /// content row) are filled with recent history — never older than
    /// `view_floor`, so a cleared screen stays cleared and a full
    /// screen stays continuous.
    pub(super) fn plan_view(&self) -> ViewPlan {
        let none = ViewPlan {
            hidden: None,
            bump: 0,
        };
        if !self.blocks_enabled || self.is_alt_screen() {
            return none;
        }
        let history = self.term.grid().history_size();
        let rows = num::i64_from_usize(self.rows);
        let hidden = self.tracker.live_prompt().map(|(start, end)| {
            (
                self.tracker.line(history, start),
                self.tracker.line(history, end),
            )
        });
        // Last row holding content once the prompt is hidden — the row
        // the renderer will anchor at the bottom.
        let last_content_line = match hidden {
            Some((start_line, _)) if (0..rows).contains(&start_line) => start_line - 1,
            _ => i64::from(self.term.grid().cursor.point.line.0),
        };
        let blank_top = (rows - 1 - last_content_line).clamp(0, rows);
        let screen_top = self.tracker.abs(history, 0);
        let max_pull = (screen_top - self.view_floor).clamp(0, num::i64_from_usize(history));
        ViewPlan {
            hidden,
            bump: num::usize_from_i64(blank_top.min(max_pull)),
        }
    }

    /// Blank the live prompt rows still inside the viewport and move the
    /// bottom-anchor row to the last row above them.
    pub(super) fn blank_hidden_prompt(
        &self,
        grid: &mut TerminalGrid,
        hidden: (i64, i64),
        offset: usize,
        at_tail: bool,
    ) {
        let blank = CellData {
            character: ' ',
            fg: self.theme.foreground,
            bg: self.theme.background,
            flags: CellFlags::empty(),
        };
        let (start_line, end_line) = hidden;
        let first_row = start_line + num::i64_from_usize(offset);
        let last_row = end_line + num::i64_from_usize(offset);
        for row in first_row.max(0)..=last_row.min(num::i64_from_usize(self.rows) - 1) {
            for col in 0..self.cols {
                grid.set(num::usize_from_i64(row), col, blank);
            }
        }
        // Anchor: bottom-hugging content against the input bar is a
        // TAIL-ONLY presentation. The moment the user scrolls, the view
        // must be a plain window over the buffer — old content enters
        // at the top edge and slides down per notch, like every
        // terminal. Keeping the anchor while scrolled pinned content to
        // the bottom edge instead, which read as "a cover being lifted"
        // (dogfood, 2026-08-15). At the tail: the row above the prompt
        // when it's in view; when the prompt sits below the viewport
        // (bump pulled it off) the whole viewport is content and the
        // renderer's default anchor (bottom row) is right; at the very
        // top there is no content to anchor.
        grid.cursor = if !at_tail || first_row >= num::i64_from_usize(self.rows) {
            None
        } else if first_row > 0 {
            Some((0, num::usize_from_i64(first_row) - 1))
        } else {
            None
        };
    }

    /// Tint completed / running spans' header rows, embolden the echo,
    /// and mark failures.
    pub(super) fn decorate_spans(&self, grid: &mut TerminalGrid, offset: usize) {
        let history = self.term.grid().history_size();
        let rows = num::i64_from_usize(self.rows);
        // Visible absolute rows: [lo, hi).
        let lo = self.tracker.abs(history, -num::i32_from_usize(offset));
        let hi = lo + rows;
        for span in self.tracker.spans() {
            if span.at_prompt() {
                continue; // the live prompt is hidden, not decorated
            }
            let header_end = span.header_end();
            if header_end <= lo || span.prompt_start >= hi {
                continue;
            }
            self.decorate_header(grid, span, lo, header_end);
        }

        // Selected-block highlight: tint EVERY visible row of the
        // selected block (header + output) with the accent-derived
        // block_selected color (alpha = strength).
        if let Some(id) = self.selected_block
            && let Some(span) = self.tracker.spans().find(|s| s.prompt_start == id).copied()
        {
            let last = self.tracker.effective_end(&span).unwrap_or(hi).min(hi);
            let tint = self.theme.ui.block_selected;
            for abs in span.prompt_start.max(lo)..last {
                let row = num::usize_from_i64(abs - lo);
                if row >= self.rows {
                    break;
                }
                for col in 0..self.cols {
                    let mut cell = *grid.get(row, col);
                    cell.bg = blend_cell(cell.bg, tint);
                    grid.set(row, col, cell);
                }
            }
        }
    }

    pub(super) fn decorate_header(
        &self,
        grid: &mut TerminalGrid,
        span: &Span,
        lo: AbsRow,
        header_end: AbsRow,
    ) {
        let failed = span.exit_code.is_some_and(|code| code != 0);
        let tint = if failed {
            self.theme.block_failed
        } else {
            self.theme.block_header
        };
        let default_bg = self.theme.background;
        let rows = num::i64_from_usize(self.rows);

        for abs in span.prompt_start.max(lo)..header_end.min(lo + rows) {
            let row = num::usize_from_i64(abs - lo);
            for col in 0..self.cols {
                let cell = grid.get(row, col);
                if cell.bg == default_bg {
                    let mut tinted = *cell;
                    tinted.bg = tint;
                    grid.set(row, col, tinted);
                }
            }
        }

        // Command echo: from the prompt's end through the last header row.
        if let Some((echo_row, echo_col)) = span.prompt_end {
            for abs in echo_row.max(lo)..header_end.min(lo + rows) {
                let row = num::usize_from_i64(abs - lo);
                let from = if abs == echo_row { echo_col } else { 0 };
                for col in from..self.cols {
                    let mut cell = *grid.get(row, col);
                    cell.flags |= CellFlags::BOLD;
                    grid.set(row, col, cell);
                }
            }
        }

        // `✘ code · duration` (failed) or a dim duration (succeeded) at
        // the right edge of the first header row, only if that space is
        // blank (a right prompt lives there otherwise).
        if span.prompt_start >= lo && span.prompt_start < lo + rows {
            let duration = span.duration.map(format_duration);
            let label = match (failed, duration) {
                (true, Some(d)) => format!("✘ {} · {d}", span.exit_code.unwrap_or(0)),
                (true, None) => format!("✘ {}", span.exit_code.unwrap_or(0)),
                (false, Some(d)) => d,
                (false, None) => return,
            };
            let row = num::usize_from_i64(span.prompt_start - lo);
            let width = label.chars().count() + 1;
            if width <= self.cols {
                let start_col = self.cols - width;
                let blank = (start_col..self.cols).all(|col| grid.get(row, col).character == ' ');
                if blank {
                    let fg = if failed {
                        self.theme.ansi(1)
                    } else {
                        self.theme.ansi(8) // dim / bright black
                    };
                    for (i, ch) in label.chars().enumerate() {
                        let mut cell = *grid.get(row, start_col + i);
                        cell.character = ch;
                        cell.fg = fg;
                        if failed {
                            cell.flags |= CellFlags::BOLD;
                        }
                        grid.set(row, start_col + i, cell);
                    }
                }
            }
        }
    }

    /// The floating header (#28): when the viewport's top row sits
    /// inside a block's OUTPUT (its header rows scrolled off above),
    /// return that block's command so the renderer can pin it along
    /// the pane's top edge.
    pub(super) fn sticky_header(&self, offset: usize) -> Option<flux_types::StickyHeader> {
        let history = self.term.grid().history_size();
        let top = self.tracker.abs(history, -num::i32_from_usize(offset));
        let span = *self.tracker.spans().find(|s| {
            !s.at_prompt()
                && s.prompt_start < top
                && s.header_end() <= top
                && s.end.is_none_or(|end| top < end)
        })?;
        let (echo_row, echo_col) = span.prompt_end?;
        let mut command = String::new();
        for r in echo_row..span.header_end() {
            let line = self.tracker.line(history, r);
            if line < -(num::i64_from_usize(history)) {
                return None; // header rows already pruned from scrollback
            }
            // The grid has no row under the screen; asking it for
            // one would end the program.
            let Some(grid_row) = self.grid_row(line) else {
                log::error!("a block header's row {r} is below the screen; no sticky header");
                return None;
            };
            let from = if r == echo_row { echo_col } else { 0 };
            command.extend(
                grid_row
                    .into_iter()
                    .take(self.cols)
                    .skip(from)
                    .map(|cell| cell.c)
                    .filter(|ch| *ch != '\0'),
            );
        }
        let command = command.trim().to_string();
        (!command.is_empty()).then(|| flux_types::StickyHeader {
            command,
            failed: span.exit_code.is_some_and(|code| code != 0),
            running: !span.is_closed(),
        })
    }

    /// Convert an alacritty color to our Color type.
    pub(super) fn convert_color(&self, color: vte::ansi::Color) -> Color {
        match color {
            vte::ansi::Color::Named(named) => self.named_color(named),
            vte::ansi::Color::Spec(rgb) => Color::from_rgb(rgb.r, rgb.g, rgb.b),
            vte::ansi::Color::Indexed(idx) => self.indexed_color(idx),
        }
    }

    /// Map named ANSI colors through the resolved theme.
    pub(super) const fn named_color(&self, color: vte::ansi::NamedColor) -> Color {
        use alacritty_terminal::vte::ansi::NamedColor;
        let t = &self.theme;
        match color {
            NamedColor::Black => t.ansi(0),
            NamedColor::Red => t.ansi(1),
            NamedColor::Green => t.ansi(2),
            NamedColor::Yellow => t.ansi(3),
            NamedColor::Blue => t.ansi(4),
            NamedColor::Magenta => t.ansi(5),
            NamedColor::Cyan => t.ansi(6),
            NamedColor::White => t.ansi(7),
            NamedColor::BrightBlack => t.ansi(8),
            NamedColor::BrightRed => t.ansi(9),
            NamedColor::BrightGreen => t.ansi(10),
            NamedColor::BrightYellow => t.ansi(11),
            NamedColor::BrightBlue => t.ansi(12),
            NamedColor::BrightMagenta => t.ansi(13),
            NamedColor::BrightCyan => t.ansi(14),
            NamedColor::BrightWhite => t.ansi(15),
            #[expect(
                clippy::match_same_arms,
                reason = "`Foreground` is the foreground by meaning; the wildcard is the fallback for names the theme has no slot for"
            )]
            NamedColor::Foreground => t.foreground,
            NamedColor::Background => t.background,
            NamedColor::Cursor => t.cursor,
            _ => t.foreground,
        }
    }

    /// Map 256-color index to RGB.
    pub(super) fn indexed_color(&self, idx: u8) -> Color {
        match idx {
            // Standard colors: the theme's sixteen, in this order
            // (the same slots `named_color` gives their names).
            0..=15 => self.theme.ansi(usize::from(idx)),
            16..=231 => {
                // 216-color cube
                let idx = idx - 16;
                let r = (idx / 36) * 51;
                let g = ((idx % 36) / 6) * 51;
                let b = (idx % 6) * 51;
                Color::from_rgb(r, g, b)
            }
            232..=255 => {
                // Grayscale ramp
                let gray = 8 + (idx - 232) * 10;
                Color::from_rgb(gray, gray, gray)
            }
        }
    }
}

/// The links in a screen of text: `text` is each row's characters
/// with the column each stands in, `runs_on` says which rows wrap
/// into the next, and `marked` are the cells a program made a link
/// itself.
///
/// A program's own links come first and as they are. Then URLs found
/// in the text, a wrapped line read as one; a URL on cells already
/// marked is left to the mark. A URL that runs off the bottom of the
/// screen (its line wraps on below the last row) is not a link: what
/// shows is not all of it, and it must not open as if it were.
pub(super) fn links_in(
    text: &[Vec<(char, usize)>],
    runs_on: &[bool],
    marked: Vec<((usize, usize), String)>,
) -> Vec<flux_types::GridLink> {
    let mut links: Vec<flux_types::GridLink> = Vec::new();
    // Cells come in reading order: neighbors with one target are one
    // link.
    for (cell, target) in marked {
        match links.last_mut() {
            Some(last)
                if last.target == target
                    && last.cells.last().is_some_and(|&(row, col)| {
                        (row, col + 1) == cell || (row + 1 == cell.0 && cell.1 == 0)
                    }) =>
            {
                last.cells.push(cell);
            }
            _ => links.push(flux_types::GridLink {
                cells: vec![cell],
                target,
            }),
        }
    }
    let taken: std::collections::HashSet<(usize, usize)> = links
        .iter()
        .flat_map(|link| link.cells.iter().copied())
        .collect();

    let rows = runs_on.len();
    // A row past the last does not run on.
    let wraps = |row: usize| runs_on.get(row).is_some_and(|runs_on| *runs_on);
    let mut first = 0;
    while first < rows {
        let mut last = first;
        while last + 1 < rows && wraps(last) {
            last += 1;
        }
        // The line goes on below the screen.
        let cut_off = wraps(last);
        let rows_of_line = || text.iter().enumerate().skip(first).take(last + 1 - first);
        let cells: Vec<(usize, usize)> = rows_of_line()
            .flat_map(|(row, chars)| chars.iter().map(move |(_, col)| (row, *col)))
            .collect();
        let line: Vec<char> = rows_of_line()
            .flat_map(|(_, chars)| chars.iter().map(|(c, _)| *c))
            .collect();
        // Cheap for the usual line, which has no colon in it.
        if line.contains(&':') {
            for (start, end) in crate::links::urls(&line) {
                // `cells` and `line` are one list read two ways, and
                // a URL found in `line` lies within it.
                let (Some(url_cells), Some(url)) = (cells.get(start..end), line.get(start..end))
                else {
                    log::error!(
                        "a URL was found at characters {start}..{end} of a line of {} ({} cells); it is not made a link",
                        line.len(),
                        cells.len()
                    );
                    continue;
                };
                let runs_off = cut_off && end == line.len();
                if runs_off || url_cells.iter().any(|cell| taken.contains(cell)) {
                    continue;
                }
                links.push(flux_types::GridLink {
                    cells: url_cells.to_vec(),
                    target: url.iter().collect(),
                });
            }
        }
        first = last + 1;
    }
    links
}
