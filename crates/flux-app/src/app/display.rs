//! Display refresh — pushing the current terminal + input state to the
//! renderer and requesting a redraw from winit. This is the narrow
//! "tell the GPU what to show" surface; the rendering code itself lives
//! entirely in `flux-renderer`.

mod history;

use super::{App, PopupState};
use flux_types::num;
use history::history_panel;

impl App {
    /// Render every pane of the current tab. The focused pane decides
    /// the window's padding color and shows the shell cursor when the
    /// PTY owns the keyboard (alt screen OR a running command — sudo,
    /// ssh, REPLs); at the prompt the input bar owns cursor display.
    pub(super) fn update_display(&mut self) {
        let Some(tab) = self.mux.focused_tab_mut() else {
            return;
        };
        let focus = tab.focus;
        let mut frames: Vec<(u64, flux_types::TerminalGrid, flux_renderer::PaneView)> = Vec::new();
        for pane in tab.visible_panes_mut() {
            let alt = pane.terminal.is_alt_screen();
            let is_focus = pane.id == focus;
            let show_cursor = is_focus && (alt || pane.terminal.is_executing());
            let grid = pane.terminal.grid_snapshot();
            frames.push((
                pane.id,
                grid,
                flux_renderer::PaneView {
                    origin: [pane.viewport.x, pane.viewport.y],
                    bottom_anchor: !alt,
                    show_cursor,
                    drives_clear_color: is_focus,
                },
            ));
        }
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        for (id, grid, view) in &frames {
            renderer.set_pane_grid(*id, grid, *view);
        }
    }

    /// Take the cursor's shape and blinking from the config: for
    /// launch, and whenever either is changed.
    pub(crate) fn apply_cursor_look(&mut self) {
        self.cursor_on = true;
        self.cursor_turns_at = self
            .config
            .cursor
            .blink
            .then(|| self.now() + super::CURSOR_BLINK);
        self.show_cursor_phase();
    }

    /// Draw the cursor as it now is: shown or, in a blink's off half,
    /// not.
    pub(crate) fn show_cursor_phase(&mut self) {
        let style = self.config.cursor.look();
        let on = self.cursor_on;
        if let Some(renderer) = &mut self.renderer {
            renderer.set_cursor(style, on);
        }
        self.update_display();
        self.update_input_display();
        self.request_redraw();
    }

    /// A key was pressed: a blinking cursor shows at once and starts
    /// its count again, so it is never hidden while you type.
    pub(crate) fn wake_cursor(&mut self) {
        if self.cursor_turns_at.is_none() {
            return;
        }
        self.cursor_turns_at = Some(self.now() + super::CURSOR_BLINK);
        if !self.cursor_on {
            self.cursor_on = true;
            let style = self.config.cursor.look();
            if let Some(renderer) = &mut self.renderer {
                renderer.set_cursor(style, true);
            }
            // The key's own handling redraws what it changes; this
            // covers a key that changes nothing on screen.
            self.update_display();
            self.update_input_display();
            self.request_redraw();
        }
    }

    /// Push every cooked pane's input bar to the renderer (the focused
    /// pane's bar carries the block cursor; unfocused bars render dim
    /// with no cursor). Re-runs layout first when any pane's chrome
    /// (alt state, editor line count) changed — that resizes only the
    /// panes whose dimensions actually changed.
    pub(super) fn update_input_display(&mut self) {
        if self.chrome_dirty() {
            self.apply_window_layout();
            self.update_display();
        }

        let Some(BarsLaidOut { bars, focus }) = self.lay_out_input_bars() else {
            return;
        };
        let WithFocus {
            history,
            anchor,
            newly_painted,
            slow,
        } = focus;
        self.slow_folders.extend(slow);
        let (history, history_shown) = history.unzip();
        self.history_shown = history_shown.unwrap_or_default();
        if newly_painted.is_some() {
            self.painted_line = newly_painted;
        }
        self.note_bar_cursor(&bars);
        let menu_room = anchor.as_ref().map_or(0.0, |at| at.room);
        let menu = self.menu_shown(menu_room);
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        renderer.set_input_bars(&bars);
        renderer.set_history_panel(history.as_ref());

        // Autocomplete popup, anchored at the focused pane's cursor.
        if let (Some(menu), Some(at)) = (menu, anchor) {
            renderer.set_autocomplete_popup(&flux_renderer::CompletionMenu {
                candidates: &menu.candidates,
                selected: menu.selected,
                pane_x: at.pane_x,
                pane_w: at.pane_width,
                col: at.col + flux_renderer::INPUT_PREFIX_COLS,
                row_y: at.row_y,
                detail: menu.detail.as_ref(),
            });
        } else if !matches!(self.popup, PopupState::Search) {
            renderer.hide_autocomplete_popup();
        }
    }

    /// Lay out the input bar of every pane at a prompt, with what
    /// goes with the focused pane's. `None` before there is a tab or
    /// a renderer.
    fn lay_out_input_bars(&self) -> Option<BarsLaidOut> {
        let tab = self.mux.focused_tab()?;
        let renderer = self.renderer.as_ref()?;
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
            cell_height: renderer.cell_metrics().height,
            history_frame,
            history_row,
            panes_top,
        };
        let mut laid = BarsLaidOut {
            bars: Vec::new(),
            focus: WithFocus::default(),
        };
        for pane in tab.visible_panes() {
            if pane.terminal.is_alt_screen() {
                continue;
            }
            let focused = pane.id == tab.focus;
            let one = self.lay_out_input_bar(pane, focused, &measures);
            laid.bars.push(one.bar);
            if focused {
                laid.focus = one.with;
            }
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
        // The bar hugs the bottom of the pane's viewport:
        // top rule + input lines + bottom rule.
        let bar_h = num::f32_from_usize(2 + lines) * measures.cell_height;
        let top_y = vp.y + vp.height - bar_h;
        // Not while the completion menu is up: it stands in the
        // same place.
        let walking = focused
            && bar_cursor(pane, true).is_some()
            && !matches!(self.popup, PopupState::Autocomplete);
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
        let anchor = focused.then(|| {
            let row_y =
                top_y + measures.cell_height * num::f32_from_usize(1 + pane.input.cursor_line());
            MenuAnchor {
                pane_x: vp.x,
                pane_width: vp.width,
                row_y,
                room: row_y - measures.panes_top,
                col: pane.input.cursor_col_in_line(),
            }
        });
        let text = pane.input.buffer().to_string();
        // Colored only where it is being typed.
        let painted = if focused && self.config.input.color && !text.is_empty() {
            self.line_paint(pane, &text)
        } else {
            LinePaint::default()
        };
        let bar = flux_renderer::InputBar {
            origin: [vp.x, top_y],
            width: vp.width,
            text,
            cursor: bar_cursor(pane, focused),
            paint: painted.paint,
        };
        let with = WithFocus {
            history,
            anchor,
            newly_painted: painted.kept,
            slow: painted.slow,
        };
        BarLaidOut { bar, with }
    }

    /// The colors of the line being typed in `pane`: as last painted
    /// when nothing they depend on has changed, worked out afresh
    /// otherwise.
    fn line_paint(&self, pane: &crate::mux::Pane, text: &str) -> LinePaint {
        let cursor = chars_before(text, pane.input.cursor());
        let folder = pane.folder();
        let names = pane.terminal.shell_names();
        let painted_for: super::PaintedFor = (
            text.to_owned(),
            cursor,
            folder.map(std::path::Path::to_path_buf),
            names.map_or(0, |names| std::sync::Arc::as_ptr(names).addr()),
        );
        if let Some((was_for, paint)) = &self.painted_line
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
                look_on_disk: folder.is_none_or(|folder| !self.slow_folders.contains(folder)),
                folder,
                home: dirs::home_dir(),
            },
            &self.theme,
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
        self.bar_cursor_drawn = bars.iter().any(|bar| bar.cursor.is_some());
        #[cfg(test)]
        {
            self.input_paint = bars
                .iter()
                .find(|bar| bar.cursor.is_some())
                .map(|bar| bar.paint.clone())
                .unwrap_or_default();
        }
    }

    /// The completion menu as it is to be drawn, if it is up: the
    /// candidates that fit in `room` (the height between the top of
    /// the panes and the cursor's row), the one stood on among them,
    /// and its card.
    fn menu_shown(&mut self, room: f32) -> Option<MenuShown> {
        let fit = self
            .renderer
            .as_ref()
            .map_or(0, |renderer| renderer.autocomplete_fit(room));
        let selected = self.autocomplete.selected_index();
        let rows = self
            .autocomplete_popup_data()
            .filter(|_| fit > 0)
            .map(|all| {
                let first = selected
                    .saturating_sub(fit - 1)
                    .min(all.len().saturating_sub(fit));
                let shown: Vec<_> = all.into_iter().skip(first).take(fit).collect();
                (first, shown)
            });
        self.menu_first = rows.as_ref().map_or(0, |(first, _)| *first);
        let Some((first, candidates)) = rows else {
            // The menu is down: what was known of an entry is
            // looked up afresh next time.
            self.menu_detail = None;
            return None;
        };
        Some(MenuShown {
            candidates,
            selected: selected.saturating_sub(first),
            detail: self.menu_detail(),
        })
    }

    /// The card beside the completion menu, for the entry stood on.
    /// The disk is asked once per entry, when the menu moves to it.
    fn menu_detail(&mut self) -> Option<flux_renderer::MenuDetail> {
        let (path, shown) = self.autocomplete.selected_path()?;
        if let Some((known, detail)) = &self.menu_detail
            && *known == path
        {
            return Some(detail.clone());
        }
        // The disk is asked on the thread that draws. A folder whose
        // entries were once slow to answer for is not asked again:
        // its entries get a card with their path and no more.
        let listed = self.autocomplete.listed().to_path_buf();
        let detail = if self.slow_folders.contains(&listed) {
            flux_renderer::MenuDetail {
                path: shown,
                ..Default::default()
            }
        } else {
            let began = std::time::Instant::now();
            let detail =
                super::menu_detail::detail(&path, &shown, std::time::SystemTime::now(), true);
            let took = began.elapsed();
            if took > crate::input_color::SLOW {
                log::warn!(
                    "looking at {} took {took:?}; entries of {} are no longer looked at",
                    path.display(),
                    listed.display()
                );
                self.slow_folders.insert(listed);
            }
            detail
        };
        self.menu_detail = Some((path, detail.clone()));
        Some(detail)
    }

    /// Candidate list for the popup, if it should be visible.
    fn autocomplete_popup_data(&self) -> Option<Vec<(String, flux_renderer::PopupKind)>> {
        if !(matches!(self.popup, PopupState::Autocomplete) && self.autocomplete.active()) {
            return None;
        }
        Some(
            self.autocomplete
                .visible_candidates()
                .iter()
                .map(|c| {
                    let kind = match c.kind {
                        flux_input::CandidateKind::Directory => flux_renderer::PopupKind::Directory,
                        flux_input::CandidateKind::File => flux_renderer::PopupKind::File,
                        flux_input::CandidateKind::Symlink => flux_renderer::PopupKind::Symlink,
                        flux_input::CandidateKind::Other => flux_renderer::PopupKind::Other,
                    };
                    // A folder is shown as it will be typed.
                    let name = match kind {
                        flux_renderer::PopupKind::Directory => format!("{}/", c.name),
                        _ => c.name.clone(),
                    };
                    (name, kind)
                })
                .collect(),
        )
    }

    pub(super) fn handle_redraw(&mut self) {
        // Drag-autoscroll advances frame-paced: while a selection drag
        // rests past the output edge, each redraw scrolls another step
        // and requests the next frame.
        self.step_drag_autoscroll();

        let Some(renderer) = &mut self.renderer else {
            return;
        };
        match renderer.render() {
            Ok(()) => self.confirm_restore(),
            Err(e) => log::error!("Render error: {e}"),
        }
    }

    pub(super) fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// Where the cursor goes in `pane`'s input bar, if it has one: only
/// the focused pane's, and only at a prompt. While a program runs,
/// keys go to it and its own cursor shows where; a second one in the
/// bar would point at a box that takes no typing. A full-screen
/// program has no bar at all.
pub(super) fn bar_cursor(pane: &crate::mux::Pane, focused: bool) -> Option<(usize, usize)> {
    (focused && !pane.terminal.is_alt_screen() && !pane.terminal.is_executing())
        .then(|| (pane.input.cursor_line(), pane.input.cursor_col_in_line()))
}

/// What the input bars are placed by.
struct BarMeasures {
    cell_height: f32,
    /// The history panel's height around its rows, and one row's.
    history_frame: f32,
    history_row: f32,
    /// Where the panes begin, under the title bar.
    panes_top: f32,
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
    /// The top of the cursor's row.
    row_y: f32,
    /// The height between the top of the panes and the cursor's row.
    room: f32,
    /// The cursor's column in its line.
    col: usize,
}

/// The colors of the line being typed.
#[derive(Default)]
struct LinePaint {
    paint: Vec<flux_renderer::InputPaint>,
    /// The line and its colors when painted afresh, to be kept.
    kept: Option<(super::PaintedFor, Vec<flux_renderer::InputPaint>)>,
    /// The folder, if the disk was slow to answer for it.
    slow: Option<std::path::PathBuf>,
}

/// What goes with the focused pane's input bar.
#[derive(Default)]
struct WithFocus {
    /// The list of past commands, while the arrows walk it, and the
    /// places in the history its rows stand for.
    history: Option<(flux_renderer::HistoryPanel, Vec<usize>)>,
    anchor: Option<MenuAnchor>,
    /// A line painted afresh this time, to be kept.
    newly_painted: Option<(super::PaintedFor, Vec<flux_renderer::InputPaint>)>,
    /// A folder the disk was slow to answer for.
    slow: Option<std::path::PathBuf>,
}

/// One pane's input bar, and what goes with it if the pane is the
/// focused one.
struct BarLaidOut {
    bar: flux_renderer::InputBar,
    with: WithFocus,
}

/// Every pane's input bar, and what goes with the focused pane's.
struct BarsLaidOut {
    bars: Vec<flux_renderer::InputBar>,
    focus: WithFocus,
}

/// The completion menu as drawn: the candidates that fit, which of
/// them is stood on, and the card beside it.
struct MenuShown {
    candidates: Vec<(String, flux_renderer::PopupKind)>,
    selected: usize,
    detail: Option<flux_renderer::MenuDetail>,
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
