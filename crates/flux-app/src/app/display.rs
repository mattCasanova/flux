//! Display refresh — pushing the current terminal + input state to the
//! renderer and requesting a redraw from winit. This is the narrow
//! "tell the GPU what to show" surface; the rendering code itself lives
//! entirely in `flux-renderer`.

mod history;
mod input_bar;

pub(super) use input_bar::bar_cursor;

use super::{App, PopupState};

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

/// The completion menu as drawn: the candidates that fit, which of
/// them is stood on, and the card beside it.
struct MenuShown {
    candidates: Vec<(String, flux_renderer::PopupKind)>,
    selected: usize,
    detail: Option<flux_renderer::MenuDetail>,
}
