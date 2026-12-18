//! The input bars: where each pane's bar sits, what its lines look
//! like, and where its cursor is.

use super::super::{App, PopupState};
use super::history::history_panel;
use flux_types::num;

impl App {
    /// Push every cooked pane's input bar to the renderer (the focused
    /// pane's bar carries the block cursor; unfocused bars render dim
    /// with no cursor). Re-runs layout first when any pane's chrome
    /// (alt state, editor line count) changed — that resizes only the
    /// panes whose dimensions actually changed.
    pub(in crate::app) fn update_input_display(&mut self) {
        self.access.mark_changed();
        if self.term.chrome_dirty() {
            self.apply_window_layout();
            self.update_display();
        }

        let Some(BarsLaidOut { bars, focused_only }) = self.lay_out_input_bars() else {
            return;
        };
        let FocusedOnly {
            history,
            anchor,
            newly_painted,
            slow,
        } = focused_only;
        self.typing.slow_folders.extend(slow);
        let (history, history_shown) = history.unzip();
        self.typing.history_shown = history_shown.unwrap_or_default();
        if newly_painted.is_some() {
            self.typing.painted_line = newly_painted;
        }
        self.note_bar_cursor(&bars);
        // No pane in focus at a prompt: no room, and a menu left up
        // from before is taken down.
        let menu_room = match &anchor {
            Some(at) => at.room,
            None => super::MenuRoom::default(),
        };
        let menu = self.menu_shown(menu_room);
        let shown = history;
        let completion = completion_strip(menu, anchor.as_ref());
        // Search shares the menu's list. Hiding the menu then would
        // take the find bar down with it.
        let hide_completion =
            completion.is_none() && !matches!(self.overlays.popup, PopupState::Search);
        {
            let Some(renderer) = &mut self.view.renderer else {
                return;
            };
            renderer.set_input_bars(&bars);
            renderer.set_history_panel(shown.as_ref());
            if let Some(strip) = &completion {
                renderer.set_autocomplete_popup(strip);
            } else if hide_completion {
                renderer.hide_autocomplete_popup();
            }
        }
        self.history_drawn = shown;
        self.bars_drawn = Some(bars);
        self.completion_drawn = completion;
    }

    /// Lay out the input bar of every pane at a prompt, with what
    /// goes with the focused pane's. `None` before there is a tab or
    /// a renderer.
    fn lay_out_input_bars(&self) -> Option<BarsLaidOut> {
        let tab = self.term.mux.focused_tab()?;
        let renderer = self.view.renderer.as_ref()?;
        let (history_frame, history_row) = renderer.history_measures();
        // Where the panes begin, under the title bar. The panel may
        // stand over a pane above its own, as a menu does; it does
        // not go above this.
        let panes_top = tab
            .visible_panes()
            .iter()
            .map(|pane| pane.viewport.y)
            .fold(f32::INFINITY, f32::min);
        let measures = BarMeasures {
            bar: renderer.input_bar_measure(),
            history_frame,
            history_row,
            panes_top,
            window_bottom: num::f32_from_u32(self.view.screen.height),
        };
        let mut laid = BarsLaidOut {
            bars: Vec::new(),
            focused_only: FocusedOnly::default(),
        };
        for pane in tab.visible_panes() {
            if pane.boxless() {
                continue;
            }
            let focused = pane.id == tab.focus;
            let one = self.lay_out_input_bar(pane, focused, &measures);
            laid.bars.push(one.bar);
            if focused {
                laid.focused_only = one.focused_only;
            }
        }
        if let Some(at) = &mut laid.focused_only.anchor {
            at.room.clear.1 = clear_bottom(at, &laid.bars);
        }
        Some(laid)
    }

    /// Lay out `pane`'s input bar. With the focused pane's go the
    /// history panel, the place of the completion menu, and the
    /// colors of the line being typed; with any other, nothing.
    fn lay_out_input_bar(
        &self,
        pane: &crate::mux::Pane,
        focused: bool,
        measures: &BarMeasures,
    ) -> BarLaidOut {
        let lines = pane.input.line_count();
        let vp = pane.viewport;
        // The bar hugs the bottom of the pane's viewport.
        let top_y = vp.y + vp.height - measures.bar.height(lines);
        // Not while the completion menu is up: it stands in the
        // same place.
        let walking = focused
            && bar_cursor(pane, true).is_some()
            && !matches!(self.overlays.popup, PopupState::Autocomplete);
        let history = walking
            .then(|| {
                history_panel(
                    &pane.input,
                    vp.x,
                    top_y,
                    vp.width,
                    measures.history_fit(top_y),
                )
            })
            .flatten();
        let anchor = focused.then(|| MenuAnchor::at(pane, top_y, measures));
        let text = pane.input.buffer().to_string();
        // Colored only where it is being typed.
        let painted = if focused && self.prefs.config.input.color && !text.is_empty() {
            self.line_paint(pane, &text)
        } else {
            LinePaint::default()
        };
        let cursor = bar_cursor(pane, focused);
        // Beside the text, never in it: the paint, the cursor, Enter
        // and undo know only what was typed.
        let suggestion = cursor
            .filter(|_| self.may_suggest())
            .and_then(|_| pane.input.suggestion());
        let bar = flux_renderer::InputBar {
            origin: [vp.x, top_y],
            width: vp.width,
            text,
            cursor,
            paint: painted.paint,
            suggestion,
        };
        let focused_only = FocusedOnly {
            history,
            anchor,
            newly_painted: painted.kept,
            slow: painted.slow,
        };
        BarLaidOut { bar, focused_only }
    }

    /// The colors of the line being typed in `pane`: as last painted
    /// when nothing they depend on has changed, worked out afresh
    /// otherwise.
    fn line_paint(&self, pane: &crate::mux::Pane, text: &str) -> LinePaint {
        let cursor = chars_before(text, pane.input.cursor());
        let folder = pane.folder();
        let names = pane.terminal.shell_names();
        let painted_for: super::super::typing::PaintedFor = (
            text.to_owned(),
            cursor,
            folder.map(std::path::Path::to_path_buf),
            names.map_or(0, |names| std::sync::Arc::as_ptr(names).addr()),
        );
        if let Some((was_for, paint)) = &self.typing.painted_line
            && *was_for == painted_for
        {
            return LinePaint {
                paint: paint.clone(),
                ..LinePaint::default()
            };
        }
        let painted = crate::input_color::paint(
            text,
            cursor,
            &crate::input_color::Around {
                names: names.map(AsRef::as_ref),
                look_on_disk: folder
                    .is_none_or(|folder| !self.typing.slow_folders.contains(folder)),
                folder,
                home: dirs::home_dir(),
            },
            &self.prefs.theme,
        );
        // This runs as keys are typed. A disk that is
        // slow to answer once is not asked again from
        // this folder.
        let slow = folder.filter(|_| painted.on_disk > crate::input_color::SLOW);
        if let Some(folder) = slow {
            log::warn!(
                "looking for files in {} took {:?}; paths typed there are no longer checked",
                folder.display(),
                painted.on_disk
            );
        }
        LinePaint {
            kept: Some((painted_for, painted.paint.clone())),
            slow: slow.map(std::path::Path::to_path_buf),
            paint: painted.paint,
        }
    }

    /// Remember whether the bars as drawn show a cursor.
    fn note_bar_cursor(&mut self, bars: &[flux_renderer::InputBar]) {
        self.view.bar_cursor_drawn = bars.iter().any(|bar| bar.cursor.is_some());
        #[cfg(test)]
        {
            let focused = bars.iter().find(|bar| bar.cursor.is_some());
            self.typing.input_paint = focused.map(|bar| bar.paint.clone()).unwrap_or_default();
            self.typing.input_bar = focused.cloned();
        }
    }
}

/// The completion menu to draw for `menu` at `anchor`. None when
/// either is missing: the menu is down.
fn completion_strip(
    menu: Option<super::MenuShown>,
    anchor: Option<&MenuAnchor>,
) -> Option<flux_types::MenuStrip> {
    let menu = menu?;
    let at = anchor?;
    let row_y = match menu.side {
        flux_renderer::MenuSide::Above => at.row_y,
        flux_renderer::MenuSide::Below => at.last_row_y,
    };
    Some(flux_types::MenuStrip {
        candidates: menu.candidates,
        selected: menu.selected,
        pane_x: at.pane_x,
        pane_w: at.pane_width,
        col: at.col + flux_renderer::INPUT_PREFIX_COLS,
        row_y,
        side: menu.side,
        count: menu.count,
        band: menu.band,
        detail: menu.detail,
    })
}

/// How far down a menu under the focused pane's bar may reach and
/// lie over no line being typed elsewhere: to the top of the nearest
/// input bar under it that is in its way, or as far as it could
/// before (the bottom of the window).
fn clear_bottom(at: &MenuAnchor, bars: &[flux_renderer::InputBar]) -> f32 {
    bars.iter()
        .filter(|bar| {
            let [x, top] = bar.origin;
            top >= at.room.under && x < at.pane_x + at.pane_width && x + bar.width > at.pane_x
        })
        .map(|bar| bar.origin[1])
        .fold(at.room.clear.1, f32::min)
}

/// Where the cursor goes in `pane`'s input bar, if it has one: only
/// the focused pane's, and only at a prompt. While a program runs,
/// keys go to it and its own cursor shows where; a second one in the
/// bar would point at a box that takes no typing. A full-screen
/// program has no bar at all, and nor has a plain shell.
pub(in crate::app) fn bar_cursor(pane: &crate::mux::Pane, focused: bool) -> Option<(usize, usize)> {
    (focused && !pane.program_has_keys())
        .then(|| (pane.input.cursor_line(), pane.input.cursor_col_in_line()))
}

/// What the input bars are placed by.
struct BarMeasures {
    /// Where a bar's parts stand.
    bar: flux_renderer::BarMeasure,
    /// The history panel's height around its rows, and one row's.
    history_frame: f32,
    history_row: f32,
    /// Where the panes begin, under the title bar.
    panes_top: f32,
    /// Where the window ends.
    window_bottom: f32,
}

impl BarMeasures {
    /// How many history rows fit between the top of the panes and an
    /// input bar whose top is at `bar_top`.
    fn history_fit(&self, bar_top: f32) -> usize {
        num::usize_from_f32(
            ((bar_top - self.panes_top - self.history_frame) / self.history_row)
                .floor()
                .max(0.0),
        )
    }
}

/// Where the completion menu hangs: the focused pane and the cursor
/// in its input bar.
struct MenuAnchor {
    pane_x: f32,
    pane_width: f32,
    /// The top of the cursor's row: a menu above ends over it.
    row_y: f32,
    /// The top of the last line being typed: a menu below starts
    /// under it, so that no line of the command is covered.
    last_row_y: f32,
    room: super::MenuRoom,
    /// The cell the cursor is in, from the start of its line.
    col: usize,
}

impl MenuAnchor {
    /// Where the menu hangs from `pane`'s input bar, whose top is at
    /// `top_y`.
    fn at(pane: &crate::mux::Pane, top_y: f32, measures: &BarMeasures) -> Self {
        let vp = pane.viewport;
        let row = |line: usize| top_y + measures.bar.line_top(line);
        let row_y = row(pane.input.cursor_line());
        let last = pane.input.line_count().saturating_sub(1);
        let last_row_y = row(last);
        let under = row(last + 1);
        Self {
            pane_x: vp.x,
            pane_width: vp.width,
            row_y,
            last_row_y,
            room: super::MenuRoom {
                row_y,
                under,
                pane: (vp.y, vp.y + vp.height),
                // Narrowed once every pane's bar is laid out.
                clear: (vp.y, measures.window_bottom),
                window: (measures.panes_top, measures.window_bottom),
            },
            col: cursor_cell(&pane.input),
        }
    }
}

/// The colors of the line being typed.
#[derive(Default)]
struct LinePaint {
    paint: Vec<flux_renderer::InputPaint>,
    /// The line and its colors when painted afresh, to be kept.
    kept: Option<(
        super::super::typing::PaintedFor,
        Vec<flux_renderer::InputPaint>,
    )>,
    /// The folder, if the disk was slow to answer for it.
    slow: Option<std::path::PathBuf>,
}

/// What only the focused pane's input bar has: the history panel,
/// the place of the completion menu, and what its line's paint
/// found out.
#[derive(Default)]
struct FocusedOnly {
    /// The list of past commands, while the arrows walk it, and the
    /// places in the history its rows stand for.
    history: Option<(flux_renderer::HistoryPanel, Vec<usize>)>,
    anchor: Option<MenuAnchor>,
    /// A line painted afresh this time, to be kept.
    newly_painted: Option<(
        super::super::typing::PaintedFor,
        Vec<flux_renderer::InputPaint>,
    )>,
    /// A folder the disk was slow to answer for.
    slow: Option<std::path::PathBuf>,
}

/// One pane's input bar, and what only the focused pane's has
/// (empty for any other pane).
struct BarLaidOut {
    bar: flux_renderer::InputBar,
    focused_only: FocusedOnly,
}

/// Every pane's input bar, and what only the focused pane's has.
struct BarsLaidOut {
    bars: Vec<flux_renderer::InputBar>,
    focused_only: FocusedOnly,
}

/// The cell the cursor is in, counted from the start of its line: a
/// wide character before it is two. The menu is hung from here.
fn cursor_cell(input: &flux_input::InputEditor) -> usize {
    let line = input.buffer().split('\n').nth(input.cursor_line());
    let Some(line) = line else {
        log::error!(
            "the cursor is on line {} of an input of {} lines; the menu hangs from its first cell",
            input.cursor_line(),
            input.line_count()
        );
        return 0;
    };
    flux_types::cells::cells_before(line, input.cursor_col_in_line())
}

/// How many characters of `text` come before byte `at` (the cursor).
fn chars_before(text: &str, at: usize) -> usize {
    let end = at.min(text.len());
    text.get(..end).map_or_else(
        || {
            log::error!("the cursor is at byte {end} of the input line, inside a character");
            text.char_indices().take_while(|(at, _)| *at < end).count()
        },
        |before| before.chars().count(),
    )
}

#[cfg(test)]
mod tests {
    use super::cursor_cell;

    /// The menu hangs from the cell the cursor is in, on the
    /// cursor's own line: a wide character before it counts two.
    /// (It was counted one, so the menu hung to the left of the
    /// cursor after CJK text.)
    #[test]
    fn the_menu_hangs_from_the_cursors_cell() {
        let mut input = flux_input::InputEditor::new();
        input.insert_str("a long first line\n\u{65e5}\u{672c}x");
        assert_eq!(cursor_cell(&input), 5, "after two wide and one plain");
        let mut seen = Vec::new();
        for _ in 0..3 {
            input.move_left();
            seen.push(cursor_cell(&input));
        }
        assert_eq!(seen, [4, 2, 0]);
        assert!(input.move_up());
        assert_eq!(cursor_cell(&input), 0, "the first line's first cell");
    }
}
