//! Display refresh — pushing the current terminal + input state to the
//! renderer and requesting a redraw from winit. This is the narrow
//! "tell the GPU what to show" surface; the rendering code itself lives
//! entirely in `flux-renderer`.

use super::{App, PopupState};
use flux_types::num;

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

    /// Push every cooked pane's input bar to the renderer (the focused
    /// pane's bar carries the block cursor; unfocused bars render dim
    /// with no cursor). Re-runs layout first when any pane's chrome
    /// (alt state, editor line count) changed — that resizes only the
    /// panes whose dimensions actually changed.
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

    pub(super) fn update_input_display(&mut self) {
        if self.chrome_dirty() {
            self.apply_window_layout();
            self.update_display();
        }

        let Some(tab) = self.mux.focused_tab() else {
            return;
        };
        let focus = tab.focus;
        let (metrics, (history_frame, history_row)) = match &self.renderer {
            Some(renderer) => (renderer.cell_metrics(), renderer.history_measures()),
            None => return,
        };
        let mut bars: Vec<flux_renderer::InputBar> = Vec::new();
        let mut slow: Option<std::path::PathBuf> = None;
        // The list of past commands, while the arrows walk it.
        let mut history: Option<(flux_renderer::HistoryPanel, Vec<usize>)> = None;
        // Where the panes begin, under the title bar. The panel may
        // stand over a pane above its own, as a menu does; it does
        // not go above this.
        let panes_top = tab
            .visible_panes()
            .iter()
            .map(|pane| pane.viewport.y)
            .fold(f32::INFINITY, f32::min);
        let mut newly_painted = None;
        // Popup anchor: (pane x, pane width, cursor row y, cursor col).
        let mut anchor: Option<(f32, f32, f32, usize)> = None;
        for pane in tab.visible_panes() {
            if pane.terminal.is_alt_screen() {
                continue;
            }
            let focused = pane.id == focus;
            let lines = pane.input.line_count();
            let vp = pane.viewport;
            // The bar hugs the bottom of the pane's viewport:
            // top rule + input lines + bottom rule.
            let bar_h = num::f32_from_usize(2 + lines) * metrics.height;
            let top_y = vp.y + vp.height - bar_h;
            // Not while the completion menu is up: it stands in the
            // same place.
            if focused
                && bar_cursor(pane, true).is_some()
                && !matches!(self.popup, PopupState::Autocomplete)
            {
                // What fits between the top of the panes and this
                // pane's input bar.
                let fit = num::usize_from_f32(
                    ((top_y - panes_top - history_frame) / history_row)
                        .floor()
                        .max(0.0),
                );
                history = history_panel(&pane.input, vp.x, top_y, vp.width, fit);
            }
            if focused {
                let cursor_row_y =
                    top_y + metrics.height * num::f32_from_usize(1 + pane.input.cursor_line());
                anchor = Some((
                    vp.x,
                    vp.width,
                    cursor_row_y,
                    pane.input.cursor_col_in_line(),
                ));
            }
            let text = pane.input.buffer().to_string();
            // Colored only where it is being typed.
            let paint = if focused && self.config.input.color && !text.is_empty() {
                let end = pane.input.cursor().min(text.len());
                let cursor = text.get(..end).map_or_else(
                    || {
                        log::error!(
                            "the cursor is at byte {end} of the input line, inside a character"
                        );
                        text.char_indices().take_while(|(at, _)| *at < end).count()
                    },
                    |before| before.chars().count(),
                );
                let folder = pane.folder();
                let names = pane.terminal.shell_names();
                let painted_for: super::PaintedFor = (
                    text.clone(),
                    cursor,
                    folder.map(std::path::Path::to_path_buf),
                    names.map_or(0, |names| std::sync::Arc::as_ptr(names).addr()),
                );
                match &self.painted_line {
                    Some((was_for, paint)) if *was_for == painted_for => paint.clone(),
                    _ => {
                        let painted = crate::input_color::paint(
                            &text,
                            cursor,
                            &crate::input_color::Around {
                                names: names.map(AsRef::as_ref),
                                look_on_disk: folder
                                    .is_none_or(|folder| !self.slow_folders.contains(folder)),
                                folder,
                                home: dirs::home_dir(),
                            },
                            &self.theme,
                        );
                        // This runs as keys are typed. A disk that is
                        // slow to answer once is not asked again from
                        // this folder.
                        if painted.on_disk > crate::input_color::SLOW
                            && let Some(folder) = folder
                        {
                            log::warn!(
                                "looking for files in {} took {:?}; paths typed there are no longer checked",
                                folder.display(),
                                painted.on_disk
                            );
                            slow = Some(folder.to_path_buf());
                        }
                        newly_painted = Some((painted_for, painted.paint.clone()));
                        painted.paint
                    }
                }
            } else {
                Vec::new()
            };
            bars.push(flux_renderer::InputBar {
                origin: [vp.x, top_y],
                width: vp.width,
                text,
                cursor: bar_cursor(pane, focused),
                paint,
            });
        }
        self.slow_folders.extend(slow);
        let (history, history_shown) = history.unzip();
        self.history_shown = history_shown.unwrap_or_default();
        if newly_painted.is_some() {
            self.painted_line = newly_painted;
        }
        self.bar_cursor_drawn = bars.iter().any(|bar| bar.cursor.is_some());
        #[cfg(test)]
        {
            self.input_paint = bars
                .iter()
                .find(|bar| bar.cursor.is_some())
                .map(|bar| bar.paint.clone())
                .unwrap_or_default();
        }
        // The menu shows the candidates that fit between the top of
        // the panes and the cursor's row, the one stood on among them.
        let menu_room = anchor.map_or(0.0, |(_, _, row_y, _)| row_y - panes_top);
        let fit = self
            .renderer
            .as_ref()
            .map_or(0, |renderer| renderer.autocomplete_fit(menu_room));
        let selected = self.autocomplete.selected_index();
        let popup_data = self
            .autocomplete_popup_data()
            .filter(|_| fit > 0)
            .map(|all| {
                let first = selected
                    .saturating_sub(fit - 1)
                    .min(all.len().saturating_sub(fit));
                let shown: Vec<_> = all.into_iter().skip(first).take(fit).collect();
                (first, shown)
            });
        self.menu_first = popup_data.as_ref().map_or(0, |(first, _)| *first);
        let detail = if popup_data.is_some() {
            self.menu_detail()
        } else {
            // The menu is down: what was known of an entry is
            // looked up afresh next time.
            self.menu_detail = None;
            None
        };
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        renderer.set_input_bars(&bars);
        renderer.set_history_panel(history.as_ref());

        // Autocomplete popup, anchored at the focused pane's cursor.
        if let (Some((first, candidates)), Some((bar_x, bar_w, row_y, cursor_col))) =
            (popup_data, anchor)
        {
            let selected = selected.saturating_sub(first);
            let anchor_col = cursor_col + flux_renderer::INPUT_PREFIX_COLS;
            renderer.set_autocomplete_popup(
                &candidates,
                selected,
                [bar_x, bar_w],
                anchor_col,
                row_y,
                detail.as_ref(),
            );
        } else if !matches!(self.popup, PopupState::Search) {
            renderer.hide_autocomplete_popup();
        }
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

/// How many commands the history panel shows at once, at most.
const HISTORY_ROWS: usize = 9;

/// The history panel for an editor that is walking back through its
/// history: the commands around the one it stands on, oldest first,
/// each with when it ran. `None` when a new command is being typed,
/// and when `fit` (how many commands' rows fit above the input bar)
/// is none.
///
/// The newest commands are shown until the walk goes above them;
/// then the list moves with it, the command stood on at the top.
fn history_panel(
    editor: &flux_input::InputEditor,
    x: f32,
    bottom: f32,
    width: f32,
    fit: usize,
) -> Option<(flux_renderer::HistoryPanel, Vec<usize>)> {
    let history = editor.history();
    let at = editor.history_cursor();
    if editor.search_query().is_none() && at.is_none() {
        return None;
    }
    let shown = HISTORY_ROWS.min(fit);
    if shown == 0 {
        return None;
    }
    // The commands on offer, as places in the history: every one,
    // or, in a search, the ones that match.
    let (places, title, searching): (Vec<usize>, String, bool) = match editor.search_query() {
        Some(query) => (
            // Less any dropped for age since the search was made.
            editor
                .search_matches()
                .iter()
                .copied()
                .filter(|place| *place >= history.first())
                .collect(),
            match (query.is_empty(), editor.search_matches().is_empty()) {
                (true, _) => "HISTORY · type to search".into(),
                (false, false) => format!("HISTORY · {query}"),
                (false, true) => format!("HISTORY · {query} · nothing matches"),
            },
            true,
        ),
        None => (
            (history.first()..history.end()).collect(),
            "HISTORY".into(),
            false,
        ),
    };
    let hint = |keys: &[&str], does: &str| flux_renderer::KeyHint {
        keys: keys.iter().map(ToString::to_string).collect(),
        does: does.into(),
    };
    let mut hints = vec![
        hint(&["↑", "↓"], "to navigate"),
        hint(&["enter"], "to run"),
        hint(&["esc"], "to dismiss"),
    ];
    if !searching {
        hints.push(hint(&["ctrl", "R"], "to search"));
    }
    let stood_on = at.and_then(|at| places.iter().position(|place| *place == at));
    let first = stood_on
        .unwrap_or(places.len())
        .min(places.len().saturating_sub(shown));
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let on_screen = || places.iter().skip(first).take(shown).copied();
    let rows = on_screen()
        .map(|index| flux_renderer::HistoryRow {
            command: history.get(index).unwrap_or_default(),
            when: history
                .at(index)
                .map(|then| flux_input::history::ago(then, now))
                .unwrap_or_default(),
        })
        .collect();
    Some((
        flux_renderer::HistoryPanel {
            x,
            bottom,
            width,
            title,
            rows,
            selected: stood_on.map(|at| at - first),
            hints,
        },
        on_screen().collect(),
    ))
}
