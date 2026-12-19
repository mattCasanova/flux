//! What the product does with an event the host has already translated,
//! and whether the loop should then end.

use flux_types::num;
use winit::event_loop::ActiveEventLoop;

use super::App;

impl App {
    /// The display's scale changed (the window moved to another
    /// monitor); `size` is the window's size in the new pixels.
    pub(crate) fn on_scale_changed(&mut self, scale: f32, size: (u32, u32)) {
        self.view.screen.width = size.0;
        self.view.screen.height = size.1;
        self.handle_scale_change(scale);
    }

    pub(crate) fn on_mouse_wheel(&mut self, delta: flux_types::Wheel) {
        if self.overlays.modal_open() {
            self.handle_overlay_wheel(delta);
        } else if self.sidebar.is_naming() {
            // A name is being typed: the wheel does nothing. Nothing
            // under the field scrolls, and no program is sent it.
        } else if self.sidebar.as_rail && self.pointer_on_sidebar() {
            // A rail lies over the panes: it does not scroll, and
            // what it covers must not. (Over the full panel, which
            // covers nothing, the wheel scrolls the pane as before.)
        } else if self.handle_menu_wheel(delta) {
            // The completion menu's list scrolled, not the pane
            // under it.
        } else if self.term.settings_shown() && self.handle_settings_wheel(delta) {
            // The page scrolled.
        } else if let Some(id) = self.surface_under_pointer() {
            // Over a surface the wheel is the surface's: no shell
            // scrolls, whichever has the focus.
            self.wheel_on_column(id, delta);
        } else {
            self.handle_mouse_wheel(delta);
        }
    }

    pub(crate) fn on_cursor_moved(&mut self, position: flux_types::Place) {
        // Every road keeps track of the pointer: the first click after
        // an overlay closes must land where the pointer is. Away from
        // where a press just changed what lies under it, the pointer
        // is guarded no longer.
        self.mouse.last_cursor_pos = position;
        self.mouse.in_window = true;
        self.drop_click_guard_once_away();
        // The edge of the sidebar is held: the move is its, and
        // nothing under the pointer hears of it.
        if self.mouse.sidebar_drag().is_some() && self.drag_sidebar_edge(position.x) {
            return;
        }
        // A divider is held: the move is its, the one that finds the
        // drag can go on no longer included. Returning here is also
        // what keeps the sidebar's hover and the rail still while it
        // is dragged, wherever the pointer goes.
        if let Some(held) = self.mouse.divider_drag() {
            self.drag_divider(held, position);
            return;
        }
        self.route_cursor_moved(position);
        self.show_pointer_shape();
        self.block_hover_moved();
        self.footer_hover_moved();
        self.column_hover_moved();
    }

    fn route_cursor_moved(&mut self, position: flux_types::Place) {
        if self.overlays.modal_open() {
            self.handle_overlay_pointer();
        } else if self.term.settings_shown() {
            // Over the page, nothing under it is hovered; beside it,
            // the sidebar still is.
            if self.handle_settings_pointer() {
                self.set_sidebar_hover(None);
            } else {
                self.hover_under_pointer();
            }
            self.aim_rail();
        } else {
            self.handle_mouse_moved(position);
        }
    }

    pub(crate) fn on_cursor_left(&mut self) {
        self.mouse.in_window = false;
        self.show_pointer_shape();
        self.set_sidebar_hover(None);
        self.aim_rail();
        if self.overlays.modal_open() {
            self.handle_overlay_pointer();
        }
        self.block_hover_moved();
        self.footer_hover_moved();
        self.column_hover_moved();
    }

    pub(crate) fn on_mouse_button(&mut self, state: flux_types::Press, button: flux_types::Button) {
        let left = button == flux_types::Button::Left;
        let pressed = state == flux_types::Press::Pressed;
        // A press begins a gesture of its own: a release owed to one
        // cut short before it, that never came, is not its to eat.
        if pressed && left {
            self.mouse.swallow_release = false;
        }
        if !pressed && self.released_a_held_edge(state, button) {
            return;
        }
        if self.overlays.modal_open() {
            match state {
                flux_types::Press::Pressed => self.handle_overlay_mouse_press(button),
                // The release of a press the overlay took and stayed
                // open for. (When the press closed it, the release
                // comes by the path below and is swallowed there.)
                flux_types::Press::Released => self.mouse.swallow_release = false,
            }
            return;
        }
        // A press while a name is typed is the naming's, wherever it
        // lands: on its row it is the field's; anywhere else it keeps
        // the name, and goes no further.
        if pressed && self.sidebar.is_naming() {
            return self.press_while_naming(left);
        }
        if self.press_on_click_guard(state, button) {
            return;
        }
        // The sidebar's edge, beside the panes or the settings page.
        if self.sidebar_edge_button(state, button) {
            return;
        }
        if self.term.settings_shown()
            && state == flux_types::Press::Pressed
            && self.handle_settings_press(button)
        {
            return;
        }
        // The release of the press that closed an overlay (or hit the
        // sidebar) is not a click on what was under it. The flag is the
        // left button's: another button's press or release between
        // leaves it for the left release it was set for.
        let swallowed = left && std::mem::take(&mut self.mouse.swallow_release);
        if swallowed && state == flux_types::Press::Released {
            return;
        }
        self.handle_mouse_input(state, button);
    }
}

impl App {
    /// The release of a held sidebar edge or divider, whatever has
    /// opened over the window since it was taken hold of: true when it
    /// was one, and it has been let go.
    fn released_a_held_edge(
        &mut self,
        state: flux_types::Press,
        button: flux_types::Button,
    ) -> bool {
        (self.mouse.sidebar_drag().is_some() && self.sidebar_edge_button(state, button))
            || (button == flux_types::Button::Left && self.divider_released())
    }
}

/// What the event loop does after an event: carry on, or end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Loop {
    Go,
    /// Flux is to end. The loop calls `exiting` on its way out, which
    /// saves the session.
    Exit,
}

impl Loop {
    /// Tell winit's loop to end, if that is what this says.
    pub(crate) fn obey(self, event_loop: &ActiveEventLoop) {
        match self {
            Self::Go => {}
            Self::Exit => event_loop.exit(),
        }
    }
}

impl App {
    /// What the loop does now: end, once Flux has decided to (see
    /// `quit.rs`), in the same event that decided it.
    pub(crate) const fn carry_on_or_exit(&self) -> Loop {
        if self.quitting { Loop::Exit } else { Loop::Go }
    }

    /// The window came back to the front. What an accessibility
    /// client reads is sent again, and the repository in front is
    /// read again: a commit may have been made from another program.
    pub(crate) fn focus_gained(&mut self) {
        self.access.mark_changed();
        self.ask_git_for_front();
    }

    /// The window lost the keyboard. The button's release may go to
    /// whatever took it: a held sidebar edge or divider is let go
    /// here. A menu closes, as the system's menus do; the palette and
    /// the other overlays stay.
    pub(crate) fn focus_lost(&mut self) {
        self.let_go_of_edges();
        if matches!(self.overlays.popup, super::PopupState::Menu(_)) {
            self.close_overlay();
        }
    }

    /// The window was covered, or came back into view. Back in view,
    /// draw where things have got to.
    pub(crate) fn set_occluded(&mut self, hidden: bool) {
        self.view.window_hidden = hidden;
        if !hidden {
            self.update_sidebar();
            self.view.request_redraw();
        }
    }

    /// The display's scale changed. The window already has its size
    /// for the new scale (the `Resized` that says so comes right
    /// after). Lay out with both new values, not the new scale
    /// against the old size: that resized every shell twice.
    pub(crate) fn on_scale_factor(&mut self, scale_factor: f64) {
        let Some(window) = &self.view.window else {
            log::error!("scale change with no window; ignoring");
            return;
        };
        let size = window.inner_size();
        self.on_scale_changed(num::f32_from_f64(scale_factor), (size.width, size.height));
    }

    /// The loop was woken: by shell output, or by a pick in the menu
    /// bar. What the loop does after it.
    pub(crate) fn on_wake(&mut self) -> Loop {
        self.run_menu_picks();
        if self.quitting {
            return Loop::Exit;
        }
        // PTY output arrived — process and redraw
        self.process_pty_output();
        // git answered: take what it said.
        self.take_git_news();
        self.view.request_redraw();
        self.carry_on_or_exit()
    }
}
