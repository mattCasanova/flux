//! Per-pane input bars — the prompt area at the bottom of each cooked
//! pane (per-split input, 2026-08-23). Claude-style box: a rule above
//! AND below the editor lines, so the input reads as its own region
//! with breathing room before the window edge. `❯ ` prompt prefix
//! (`  ` continuation indent for multi-line); the focused pane's bar
//! carries the block cursor, unfocused bars draw dim. Alt-screen panes
//! have no bar. The rules and the room around the lines are the UI's
//! measures ([`BarMeasure`]); only the lines go by the terminal's.

use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit::measure;
use flux_types::{Color, cells, num};

mod hit;

pub(crate) use hit::Bars;
pub use hit::InputBarHit;

/// Between the output and the bar's top rule, in points: the output
/// runs down to the bar.
const BAR_GAP: f32 = 1.0;

/// Between a rule and the bar's lines, in points.
const BAR_PAD: f32 = 8.0;

/// Where the parts of an input bar stand, in pixels down from its top:
/// a gap under the output, the top rule, room, the lines a terminal
/// cell high each, room, and the bottom rule at its foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarMeasure {
    /// The top rule's top.
    top_rule: f32,
    /// How thick a rule is: a whole number of pixels.
    rule: f32,
    /// Between a rule and the lines.
    pad: f32,
    /// A line's height: the terminal's cell.
    line: f32,
}

impl BarMeasure {
    /// The top of the top rule: the gap over it.
    #[must_use]
    pub const fn top_rule(&self) -> f32 {
        self.top_rule
    }

    /// The top of line `index`.
    #[must_use]
    pub fn line_top(&self, index: usize) -> f32 {
        self.top_rule + self.rule + self.pad + num::f32_from_usize(index) * self.line
    }

    /// The height of a bar of `lines` lines, its bottom rule's foot.
    #[must_use]
    pub fn height(&self, lines: usize) -> f32 {
        self.line_top(lines) + self.pad + self.rule
    }

    /// The tops of the rules of a bar of `lines` lines.
    fn rules(&self, lines: usize) -> [f32; 2] {
        [self.top_rule, self.height(lines) - self.rule]
    }
}

/// Prompt prefix for line 0.
const PROMPT: &str = "❯ ";
/// Continuation indent for lines 1+. Same width as the prompt so
/// columns stay aligned.
const CONTINUATION: &str = "  ";
/// Character width of both prefixes (must match). Public so the app
/// can place things (the autocomplete popup) under the cursor column.
pub const PREFIX_CHARS: usize = 2;

/// One pane's input bar, positioned by the app's layout.
#[derive(Debug, Clone)]
pub struct InputBar {
    /// Top-left pixel of the bar: the gap over its top rule.
    pub origin: [f32; 2],
    /// Bar width in pixels (the pane's width).
    pub width: f32,
    /// Editor buffer (may hold `\n`).
    pub text: String,
    /// Cursor `(row, col)` in character coordinates — Some only on the
    /// focused pane's bar. The bar works out the cells: a wide
    /// character before the cursor moves it two.
    pub cursor: Option<(usize, usize)>,
    /// Colors for parts of `text`, by character position (newlines
    /// counted). Empty for one plain color.
    pub paint: Vec<InputPaint>,
    /// The rest of a past command, offered after the cursor: drawn
    /// dim from the end of the cursor's line, a block cursor on its
    /// first character. Not part of `text`, so not painted. As much of
    /// its first line as fits in the bar is drawn, and `…` after that
    /// when it is not all (the bar does not grow for it). Drawn only
    /// with a cursor; the app gives one only with the cursor at the
    /// end of the text.
    pub suggestion: Option<String>,
}

/// How to draw characters `start..end` of an input bar's text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputPaint {
    /// Index of the first character painted.
    pub start: usize,
    /// Index one past the last character painted.
    pub end: usize,
    /// `None` keeps the bar's own text color.
    pub color: Option<Color>,
    /// Draw a line under these characters.
    pub underline: bool,
}

/// How one character of a bar's text is painted: its color if it
/// has one of its own, and whether it is underlined.
type Painted = (Option<Color>, bool);

/// The paint for each character of the whole text of `bar`. Empty
/// for a bar that is all one color: one nobody is typing in, or one
/// with no paint.
fn painted(bar: &InputBar) -> Vec<Painted> {
    let mut painted = Vec::new();
    if bar.cursor.is_some() && !bar.paint.is_empty() {
        painted.resize(bar.text.chars().count(), (None, false));
        for paint in &bar.paint {
            let end = paint.end.min(painted.len());
            for slot in painted.iter_mut().take(end).skip(paint.start) {
                *slot = (paint.color, paint.underline);
            }
        }
    }
    painted
}

/// How many cells the cursor covers on character `col` of `text`:
/// that character's; at the end of the line, the first of `after`
/// (what is offered there); one where there is no character, or on
/// one of no width. No more than `left`, the cells from the cursor
/// to the bar's edge, while there are any: a wide character on the
/// last column does not take the block past the edge.
fn cursor_cells(text: &str, col: usize, after: &str, left: usize) -> usize {
    let under = if col == text.chars().count() {
        after.chars().next()
    } else {
        text.chars().nth(col)
    };
    let cells = match under {
        Some(under) => cells::char_cells(under),
        None => 1,
    };
    cells.min(left).max(1)
}

/// What `bar` offers after its cursor, as drawn on line `index` in
/// `room`, the cells left after the line's text: as much of the
/// first line of its suggestion as fits, and `…` after it, in a cell
/// of the room, when that is not all of the suggestion. Empty on a
/// line the cursor is not on, with nothing offered, and with no room.
fn offered_on(bar: &InputBar, index: usize, room: usize) -> String {
    let on_line = bar.cursor.is_some_and(|(row, _)| row == index);
    let Some(rest) = bar.suggestion.as_deref().filter(|_| on_line) else {
        return String::new();
    };
    let (first, goes_on) = match rest.split_once('\n') {
        Some((first, _)) => (first, true),
        None => (rest, false),
    };
    if !goes_on && cells::str_cells(first) <= room {
        return first.to_owned();
    }
    let Some(before_mark) = room.checked_sub(1) else {
        return String::new();
    };
    let shown = cells::chars_that_fit(first, before_mark);
    first.chars().take(shown).chain(['…']).collect()
}

/// One line of a bar's text, and where it is.
struct Line<'t> {
    /// Which line of the text it is, from 0.
    index: usize,
    text: &'t str,
    /// The cells between the prompt and the text: none for a line of
    /// the text; for what is offered after the cursor, those of the
    /// line it follows.
    from: usize,
    /// The top of the line, in pixels.
    y: f32,
    /// The paint of the whole text, and where this line starts in it.
    painted: &'t [Painted],
    start: usize,
}

impl Renderer {
    /// Rebuild every pane's input bar.
    pub fn set_input_bars(&mut self, bars: &[InputBar]) {
        let mut instances = std::mem::take(&mut self.input_bars.instances);
        instances.clear();
        let measure = self.input_bar_measure();
        let rects = bars.iter().map(|bar| hit::rect(bar, measure)).collect();
        for bar in bars {
            self.input_bar(bar, &mut instances);
        }
        self.input_bars.place(instances, rects);
        self.rebuild_combined_buffer();
    }

    /// Where the parts of an input bar stand on this screen.
    #[must_use]
    pub fn input_bar_measure(&self) -> BarMeasure {
        let px = |points| measure::px(points, self.ui_scale);
        BarMeasure {
            top_rule: px(BAR_GAP),
            rule: px(measure::HAIRLINE).max(1.0),
            pad: px(BAR_PAD),
            line: self.atlas.cell_height,
        }
    }

    /// One bar: a rule above and below its lines, so that it reads as
    /// a bordered box, then each line of its text.
    fn input_bar(&mut self, bar: &InputBar, instances: &mut Vec<CellInstance>) {
        let at = self.input_bar_measure();
        let [bar_x, bar_y] = bar.origin;
        let line_count = bar.text.split('\n').count().max(1);
        for y in at.rules(line_count) {
            instances.push(CellInstance::solid(
                [bar_x, bar_y + y],
                [bar.width.max(0.0), at.rule],
                self.ui.input_rule,
            ));
        }

        let painted = painted(bar);
        // Where each line starts in the whole text.
        let mut start = 0;
        for (index, text) in bar.text.split('\n').enumerate() {
            let line = Line {
                index,
                text,
                from: 0,
                y: bar_y + at.line_top(index),
                painted: &painted,
                start,
            };
            self.input_line(bar, &line, instances);
            // The newline is a character of the text too.
            start += text.chars().count() + 1;
        }
    }

    /// One line of a bar: its prompt, the cursor if it is on this
    /// line, its text, and what is offered after the cursor.
    fn input_line(&mut self, bar: &InputBar, line: &Line<'_>, instances: &mut Vec<CellInstance>) {
        self.input_prefix(bar, line, instances);
        let cursor_col = self.cursor_col_on(bar, line);
        let cols = self.bar_cols(bar);
        let room = cols.saturating_sub(PREFIX_CHARS + cells::str_cells(line.text));
        let offered = offered_on(bar, line.index, room);
        let block = self.cursor_style == crate::CursorStyle::Block;
        // A block goes under its character; an underline over it, or
        // a letter's tail would cut it.
        let mut late_cursor: Option<CellInstance> = None;
        if let Some(col) = cursor_col {
            let before = PREFIX_CHARS + cells::cells_before(line.text, col);
            let x = bar.origin[0] + num::f32_from_usize(before) * self.atlas.cell_width;
            let (position, [width, height]) = self.cursor_rect(x, line.y);
            let left = cols.saturating_sub(before);
            let span = num::f32_from_usize(cursor_cells(line.text, col, &offered, left));
            let cursor = CellInstance::solid(position, [width * span, height], self.ui.cursor);
            if block {
                instances.push(cursor);
            } else {
                late_cursor = Some(cursor);
            }
        }
        self.input_text(bar, line, cursor_col, instances);
        self.input_offered(bar, line, &offered, instances);
        instances.extend(late_cursor);
    }

    /// How many whole cells wide `bar` is, the prompt's included.
    fn bar_cols(&self, bar: &InputBar) -> usize {
        num::usize_from_f32(bar.width / self.atlas.cell_width)
    }

    /// The column of the cursor on `line`: `None` when it is on
    /// another line, or in the off half of a blink.
    fn cursor_col_on(&self, bar: &InputBar, line: &Line<'_>) -> Option<usize> {
        bar.cursor
            .filter(|&(row, _)| row == line.index && self.cursor_on)
            .map(|(_, col)| col)
    }

    /// What is offered after the cursor (`offered`, from
    /// [`offered_on`]), dim, from where the text of `line` ends. A
    /// block cursor at the end of the line is on its first character.
    fn input_offered(
        &mut self,
        bar: &InputBar,
        line: &Line<'_>,
        offered: &str,
        instances: &mut Vec<CellInstance>,
    ) {
        if offered.is_empty() {
            return;
        }
        let dim = vec![(Some(self.ui.input_dim), false); offered.chars().count()];
        let after = Line {
            index: line.index,
            text: offered,
            from: cells::str_cells(line.text),
            y: line.y,
            painted: &dim,
            start: 0,
        };
        let at_end = line.text.chars().count();
        let on_first = self
            .cursor_col_on(bar, line)
            .filter(|&col| col == at_end)
            .map(|_| 0);
        self.input_text(bar, &after, on_first, instances);
    }

    /// The prompt before a bar's first line, or the indent before
    /// each line after it.
    fn input_prefix(&mut self, bar: &InputBar, line: &Line<'_>, instances: &mut Vec<CellInstance>) {
        let cell_w = self.atlas.cell_width;
        let max_cols = self.bar_cols(bar);
        let prefix = if line.index == 0 {
            PROMPT
        } else {
            CONTINUATION
        };
        let color = if bar.cursor.is_some() {
            self.ui.input_prompt
        } else {
            self.ui.input_dim
        };
        for (i, ch) in prefix.chars().enumerate() {
            if i >= max_cols {
                break;
            }
            if ch != ' ' {
                self.render_glyph(
                    ch,
                    self.default_style,
                    bar.origin[0] + num::f32_from_usize(i) * cell_w,
                    line.y,
                    self.atlas.baseline_offset,
                    color,
                    self.clear_color,
                    instances,
                );
            }
        }
    }

    /// The characters of one line, each as it is painted. The one
    /// under a block cursor (at `cursor_col`) is in the cursor's own
    /// text color.
    fn input_text(
        &mut self,
        bar: &InputBar,
        line: &Line<'_>,
        cursor_col: Option<usize>,
        instances: &mut Vec<CellInstance>,
    ) {
        let (cell_w, cell_h) = (self.atlas.cell_width, self.atlas.cell_height);
        let max_cols = self.bar_cols(bar);
        let block = self.cursor_style == crate::CursorStyle::Block;
        let (lines, baseline) = (self.atlas.text_lines, self.atlas.baseline_offset);
        let mut under = Vec::new();
        let text_fg = if bar.cursor.is_some() {
            self.ui.input_text
        } else {
            self.ui.input_dim
        };
        // A character stands after the cells of those before it: a
        // wide one takes two, as it does in the grid above.
        for at in cells::placed(line.text) {
            let col = PREFIX_CHARS + line.from + at.col;
            if col + at.cells > max_cols {
                break;
            }
            let (i, ch) = (at.index, at.character);
            let x = bar.origin[0] + num::f32_from_usize(col) * cell_w;
            // No paint for this character: the bar's own color.
            let (color, underline) = line
                .painted
                .get(line.start + i)
                .copied()
                .unwrap_or((None, false));
            let own = color.unwrap_or(text_fg);
            let on_cursor = cursor_col == Some(i);
            // A line under the character's cells, placed from the
            // baseline as in the grid, and drawn after the row's
            // glyphs: a glyph's box would cut it.
            if underline && !on_cursor {
                let top = lines.underline_top(line.y, baseline, cell_h);
                let wide = cell_w * num::f32_from_usize(at.cells);
                under.push(CellInstance::solid([x, top], [wide, lines.thick], own));
            }
            if ch == ' ' {
                continue;
            }
            let (fg, bg) = if block && on_cursor {
                (self.ui.cursor_text, self.ui.cursor)
            } else {
                (own, self.clear_color)
            };
            let style = self.default_style;
            self.render_glyph(ch, style, x, line.y, baseline, fg, bg, instances);
        }
        instances.append(&mut under);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bar with `rest` offered after its cursor, on line 0.
    fn offering(rest: &str) -> InputBar {
        InputBar {
            origin: [0.0, 0.0],
            width: 100.0,
            text: String::new(),
            cursor: Some((0, 0)),
            paint: Vec::new(),
            suggestion: Some(rest.into()),
        }
    }

    /// What is offered is drawn whole when it fits and goes on past no
    /// newline. Otherwise as much as fits is drawn, with `…` in the
    /// cell after it: cut at the bar's edge as at a newline, and with
    /// a wide character that would end past the room left out.
    #[test]
    fn what_is_offered_is_cut_with_a_mark_where_it_does_not_fit() {
        let cases = [
            ("status", 6, "status"),
            ("status", 9, "status"),
            ("status", 5, "stat…"),
            ("status", 1, "…"),
            ("status", 0, ""),
            ("f\ndone", 9, "f…"),
            ("f\ndone", 2, "f…"),
            ("fi\ndone", 2, "f…"),
            ("\u{65e5}\u{672c}", 4, "\u{65e5}\u{672c}"),
            ("\u{65e5}\u{672c}", 3, "\u{65e5}…"),
            ("\u{65e5}\u{672c}", 2, "…"),
        ];
        for (rest, room, drawn) in cases {
            assert_eq!(
                offered_on(&offering(rest), 0, room),
                drawn,
                "{rest:?} in {room}"
            );
        }
    }

    /// Nothing is offered on a line the cursor is not on, nor with no
    /// cursor at all.
    #[test]
    fn what_is_offered_is_only_on_the_cursor_line() {
        let mut bar = offering("status");
        assert_eq!(offered_on(&bar, 1, 9), "");
        bar.cursor = None;
        assert_eq!(offered_on(&bar, 0, 9), "");
    }

    /// The cursor covers its character's cells, or at the end of the
    /// line those of the first character offered; one with none, or
    /// on a character of no width. Never past the bar's edge while
    /// any cell is left before it.
    #[test]
    fn the_cursor_covers_its_character_inside_the_bar() {
        let text = "a\u{65e5}e\u{301}";
        let cases = [
            ((text, 0, ""), 9, 1),
            ((text, 1, ""), 9, 2),
            ((text, 1, ""), 1, 1),
            ((text, 3, ""), 9, 1),
            ((text, 4, ""), 9, 1),
            ((text, 4, "\u{672c}"), 9, 2),
            ((text, 4, "\u{672c}"), 1, 1),
            ((text, 4, "\u{672c}"), 0, 1),
        ];
        for ((text, col, after), left, covered) in cases {
            let what = format!("{col} of {text:?} then {after:?}, {left} left");
            assert_eq!(cursor_cells(text, col, after, left), covered, "{what}");
        }
    }
}
