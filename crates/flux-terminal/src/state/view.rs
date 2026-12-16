//! What a pane shows: the grid snapshot handed to the renderer —
//! which rows are in view, the hidden live prompt, block header
//! decoration, the sticky header, and color resolution.

use super::{
    AbsRow, Cell, CellData, CellFlags, Color, Dimensions, Point, Scroll, Span, TerminalGrid,
    TerminalState, num, vte,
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

/// True for a block whose command ended with a code other than 0.
fn failed(span: &Span) -> bool {
    span.exit_code.is_some_and(|code| code != 0)
}

/// Alacritty's flags for a cell, as the renderer's.
#[inline]
fn cell_flags(from: alacritty_terminal::term::cell::Flags, selected: bool) -> CellFlags {
    use alacritty_terminal::term::cell::Flags;
    let mut flags = CellFlags::empty();
    if selected {
        flags |= CellFlags::SELECTION;
    }
    if from.contains(Flags::BOLD) {
        flags |= CellFlags::BOLD;
    }
    if from.contains(Flags::ITALIC) {
        flags |= CellFlags::ITALIC;
    }
    if from.contains(Flags::UNDERLINE) {
        flags |= CellFlags::UNDERLINE;
    }
    if from.contains(Flags::HIDDEN) {
        flags |= CellFlags::HIDDEN;
    }
    if from.contains(Flags::DIM_BOLD) {
        flags |= CellFlags::DIM;
    }
    if from.contains(Flags::WIDE_CHAR) {
        flags |= CellFlags::WIDE_CHAR;
    }
    flags
}

/// What the viewport's rows hold, kept as its cells go by, for
/// finding links once they are all in: each row's characters with the
/// column each stands in, whether the row runs on into the next, and
/// the cells a program marked as a link itself (OSC 8), with its
/// target.
struct RowsRead {
    text: Vec<Vec<(char, usize)>>,
    runs_on: Vec<bool>,
    marked: Vec<((usize, usize), String)>,
}

impl RowsRead {
    fn new(rows: usize) -> Self {
        Self {
            text: vec![Vec::new(); rows],
            runs_on: vec![false; rows],
            marked: Vec::new(),
        }
    }

    /// Take note of the cell at `row`, `col` (a place in view).
    #[inline]
    fn note(&mut self, row: usize, col: usize, cell: &Cell) {
        use alacritty_terminal::term::cell::Flags;
        // The second cell of a wide character holds nothing: left
        // out, so a URL with one in it is not cut there.
        // Both lists have a place for every row on screen, and `row`
        // is one.
        if !cell.flags.contains(Flags::WIDE_CHAR_SPACER)
            && let Some(chars) = self.text.get_mut(row)
        {
            chars.push((cell.c, col));
        }
        if let Some(runs_on) = self.runs_on.get_mut(row) {
            *runs_on |= cell.flags.contains(Flags::WRAPLINE);
        }
        if let Some(link) = cell.hyperlink() {
            self.marked.push(((row, col), link.uri().to_string()));
        }
    }
}

/// Underline every cell of the grid's links.
fn underline_links(grid: &mut TerminalGrid) {
    let cols = grid.cols;
    for link in &grid.links {
        for &(row, col) in &link.cells {
            // A link's cells are cells of this grid: they were read
            // off it.
            if let Some(cell) = grid.cells.get_mut(row * cols + col) {
                cell.flags |= CellFlags::UNDERLINE;
            }
        }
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

        // Scrolled up, the cursor converts to a row at/below the
        // viewport bottom and is not in view.
        if let Some(cursor) = self.place_in_view(content.cursor.point, display_offset) {
            grid.cursor = Some(cursor);
        }
        grid.cursor_hidden = matches!(content.cursor.shape, vte::ansi::CursorShape::Hidden);

        // Selection range in grid coordinates — alacritty resolves the
        // content-anchored selection against the current viewport.
        let selection_range = content.selection;

        let mut read = RowsRead::new(self.rows);
        for cell in content.display_iter {
            let Some((col, row)) = self.place_in_view(cell.point, display_offset) else {
                continue;
            };
            let selected = selection_range.is_some_and(|range| range.contains(cell.point));
            let (fg, bg) = self.cell_colors(cell.cell);
            read.note(row, col, cell.cell);
            grid.set(
                row,
                col,
                CellData {
                    character: cell.c,
                    fg,
                    bg,
                    flags: cell_flags(cell.flags, selected),
                },
            );
        }

        grid.links = links_in(&read.text, &read.runs_on, read.marked);
        underline_links(&mut grid);
        grid
    }

    /// Where a point of the grid shows in the viewport, as (column,
    /// row); `None` if it is not in view.
    #[inline]
    fn place_in_view(&self, point: Point, display_offset: i32) -> Option<(usize, usize)> {
        let col = point.column.0;
        let row = point.line.0 + display_offset;
        if row < 0 {
            return None;
        }
        let row = num::usize_from_i32(row);
        (col < self.cols && row < self.rows).then_some((col, row))
    }

    /// The colors a cell shows in: its text's, then its background's.
    #[inline]
    fn cell_colors(&self, cell: &Cell) -> (Color, Color) {
        use alacritty_terminal::term::cell::Flags;
        // Bold text in the bright variant of its color, where the
        // theme asks for it and the color has one.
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
        if cell.flags.contains(Flags::INVERSE) {
            (bg, fg)
        } else {
            (fg, bg)
        }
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

    /// Dress one block's header rows: tinted, the command in bold,
    /// and how it ended at the right edge. `lo` is the absolute row
    /// at the top of the view.
    pub(super) fn decorate_header(
        &self,
        grid: &mut TerminalGrid,
        span: &Span,
        lo: AbsRow,
        header_end: AbsRow,
    ) {
        let hi = header_end.min(lo + num::i64_from_usize(self.rows));
        self.tint_header(grid, span, lo, hi);
        self.embolden_echo(grid, span, lo, hi);
        self.label_outcome(grid, span, lo);
    }

    /// Give the header rows in view (up to `hi`) the block's tint,
    /// where a cell has no background of its own.
    fn tint_header(&self, grid: &mut TerminalGrid, span: &Span, lo: AbsRow, hi: AbsRow) {
        let tint = if failed(span) {
            self.theme.block_failed
        } else {
            self.theme.block_header
        };
        let default_bg = self.theme.background;
        for abs in span.prompt_start.max(lo)..hi {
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
    }

    /// Make the command echo bold: from the prompt's end through the
    /// last header row in view (up to `hi`).
    fn embolden_echo(&self, grid: &mut TerminalGrid, span: &Span, lo: AbsRow, hi: AbsRow) {
        let Some((echo_row, echo_col)) = span.prompt_end else {
            return;
        };
        for abs in echo_row.max(lo)..hi {
            let row = num::usize_from_i64(abs - lo);
            let from = if abs == echo_row { echo_col } else { 0 };
            for col in from..self.cols {
                let mut cell = *grid.get(row, col);
                cell.flags |= CellFlags::BOLD;
                grid.set(row, col, cell);
            }
        }
    }

    /// Write `✘ code · duration` (failed) or a dim duration
    /// (succeeded) at the right edge of the first header row, only if
    /// that space is blank (a right prompt lives there otherwise).
    fn label_outcome(&self, grid: &mut TerminalGrid, span: &Span, lo: AbsRow) {
        let rows = num::i64_from_usize(self.rows);
        if span.prompt_start < lo || span.prompt_start >= lo + rows {
            return;
        }
        let failed = failed(span);
        let duration = span.duration.map(format_duration);
        let label = match (failed, duration) {
            (true, Some(d)) => format!("✘ {} · {d}", span.exit_code.unwrap_or(0)),
            (true, None) => format!("✘ {}", span.exit_code.unwrap_or(0)),
            (false, Some(d)) => d,
            (false, None) => return,
        };
        let row = num::usize_from_i64(span.prompt_start - lo);
        let width = label.chars().count() + 1;
        if width > self.cols {
            return;
        }
        let start_col = self.cols - width;
        let blank = (start_col..self.cols).all(|col| grid.get(row, col).character == ' ');
        if !blank {
            return;
        }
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
    let mut links = marked_links(marked);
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
        let rows_of_line = || text.iter().enumerate().skip(first).take(last + 1 - first);
        let line = WrappedLine {
            cells: rows_of_line()
                .flat_map(|(row, chars)| chars.iter().map(move |(_, col)| (row, *col)))
                .collect(),
            chars: rows_of_line()
                .flat_map(|(_, chars)| chars.iter().map(|(c, _)| *c))
                .collect(),
            cut_off: wraps(last),
        };
        line.push_urls(&taken, &mut links);
        first = last + 1;
    }
    links
}

/// The links a program marked itself (OSC 8), from their cells in
/// reading order: neighbors with one target are one link.
fn marked_links(marked: Vec<((usize, usize), String)>) -> Vec<flux_types::GridLink> {
    let mut links: Vec<flux_types::GridLink> = Vec::new();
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
    links
}

/// One line of text as it was written, however many rows it wraps
/// over. `cells` and `chars` are one list read two ways: where each
/// character stands, and what it is.
struct WrappedLine {
    cells: Vec<(usize, usize)>,
    chars: Vec<char>,
    /// The line goes on below the screen.
    cut_off: bool,
}

impl WrappedLine {
    /// Add a link for each URL in the line, but for one on cells
    /// already `taken` and one that runs off the screen.
    fn push_urls(
        &self,
        taken: &std::collections::HashSet<(usize, usize)>,
        links: &mut Vec<flux_types::GridLink>,
    ) {
        // Cheap for the usual line, which has no colon in it.
        if !self.chars.contains(&':') {
            return;
        }
        for (start, end) in crate::links::urls(&self.chars) {
            // A URL found in `chars` lies within it.
            let (Some(url_cells), Some(url)) =
                (self.cells.get(start..end), self.chars.get(start..end))
            else {
                log::error!(
                    "a URL was found at characters {start}..{end} of a line of {} ({} cells); it is not made a link",
                    self.chars.len(),
                    self.cells.len()
                );
                continue;
            };
            let runs_off = self.cut_off && end == self.chars.len();
            if runs_off || url_cells.iter().any(|cell| taken.contains(cell)) {
                continue;
            }
            links.push(flux_types::GridLink {
                cells: url_cells.to_vec(),
                target: url.iter().collect(),
            });
        }
    }
}
