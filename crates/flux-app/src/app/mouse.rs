//! Mouse selection — click/drag state machine, pixel→cell mapping,
//! xterm mouse-protocol forwarding, and drag-to-autoscroll.
//!
//! Selection lives in the TERMINAL (alacritty's content-anchored
//! model, absolute scrollback coordinates), not in viewport cells:
//! it survives scrolling and new output, and dragging past the edge
//! of the output area auto-scrolls so a selection can span far more
//! than one screen. Highlighting arrives back via the SELECTION cell
//! flag on grid snapshots.
//!
//! When a raw-mode program has requested mouse reporting (vim
//! `mouse=a`, htop, Claude Code), events are encoded and forwarded to
//! the PTY instead; Shift bypasses forwarding for a local selection.

mod place;
mod press;
mod report;

use report::{MOUSE_BTN_HOVER, MOUSE_DRAG_FLAG};
pub(super) use report::{MOUSE_BTN_LEFT, MOUSE_BTN_WHEEL_DOWN, MOUSE_BTN_WHEEL_UP};

use flux_types::num;
use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};

use flux_types::CellPos;

use super::App;
/// Minimum interval between drag-autoscroll steps (per scrolled line).
const AUTOSCROLL_TICK: Duration = Duration::from_millis(30);

#[expect(
    clippy::struct_excessive_bools,
    reason = "split into smaller parts in the App refactor (code-quality-gates plan)"
)]
pub(crate) struct MouseState {
    last_click_at: Option<Instant>,
    last_click_pos: Option<PhysicalPosition<f64>>,
    click_count: u32,
    is_dragging: bool,
    pub(super) last_cursor_pos: PhysicalPosition<f64>,
    /// Lines-per-tick drag-autoscroll: positive = scrolling up into
    /// history (pointer above the output), negative = down, 0 = off.
    autoscroll: i32,
    last_autoscroll: Option<Instant>,
    /// Left button is held and events are being forwarded to the PTY
    /// (program requested mouse reporting).
    forwarding_drag: bool,
    /// Last cell a forwarded drag event was sent for — dedupes the
    /// sub-cell motion spam.
    last_forwarded_cell: Option<CellPos>,
    /// The press that closed an overlay was consumed; the release
    /// that follows it must be too, or it would act as a click on
    /// whatever sits under the pointer.
    pub(super) swallow_release: bool,
    /// The sidebar's edge is being dragged, to make it wider or
    /// narrower.
    /// (`Some`: the width it had when taken hold of.)
    pub(super) sidebar_drag: Option<f32>,
    /// The pointer is drawn as the two-way arrow of a divider that
    /// can be dragged.
    pub(super) resize_pointer: bool,
    /// When and where a press last took a row of the completion menu
    /// or the history panel (or landed on either).
    pub(super) took_row: Option<(Instant, PhysicalPosition<f64>)>,
    /// Where the pointer was when a click on one overlay opened
    /// another. Until the pointer moves away from there, clicks pick
    /// nothing: the second click of a double-click must not land on
    /// whatever row the new overlay put under it.
    pub(super) overlay_click_guard: Option<PhysicalPosition<f64>>,
    /// The pointer is over the window. `last_cursor_pos` goes stale
    /// once it leaves; nothing may be hovered from it then.
    pub(super) in_window: bool,
}

impl Default for MouseState {
    fn default() -> Self {
        Self {
            last_click_at: None,
            last_click_pos: None,
            click_count: 0,
            is_dragging: false,
            last_cursor_pos: PhysicalPosition::new(0.0, 0.0),
            autoscroll: 0,
            last_autoscroll: None,
            forwarding_drag: false,
            last_forwarded_cell: None,
            swallow_release: false,
            sidebar_drag: None,
            resize_pointer: false,
            took_row: None,
            overlay_click_guard: None,
            in_window: false,
        }
    }
}

impl MouseState {
    /// The left button is held on a drag begun in a pane: a
    /// selection, or one forwarded to the program there.
    pub(crate) const fn dragging(&self) -> bool {
        self.is_dragging || self.forwarding_drag
    }
}

impl App {
    pub(super) fn handle_mouse_moved(&mut self, pos: PhysicalPosition<f64>) {
        self.mouse.last_cursor_pos = pos;
        self.mouse.in_window = true;

        // Sidebar hover (not while dragging a selection across it).
        let over_tab = if self.mouse.dragging() {
            None
        } else {
            self.tab_at_pixel(pos.x, pos.y)
        };
        self.set_sidebar_hover(over_tab);
        self.aim_rail();
        // On the panel the pointer is the panel's: the program under
        // an open rail is not told of it.
        if !self.mouse.dragging() && self.on_sidebar(pos.x, pos.y) {
            return;
        }

        // Forwarded drag: stream cell-granular drag events to the
        // program while the left button is held, if it asked for them.
        if self.mouse.forwarding_drag {
            let reports_drag = self
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::reports_mouse_drag);
            if reports_drag
                && let Some(cell) = self.pixel_to_cell(pos)
                && self.mouse.last_forwarded_cell != Some(cell)
            {
                self.mouse.last_forwarded_cell = Some(cell);
                self.forward_mouse(MOUSE_BTN_LEFT | MOUSE_DRAG_FLAG, cell, true);
            }
            return;
        }

        // Hover motion (DECSET 1003 any-event tracking): programs like
        // Claude Code want to see the pointer move even with no button
        // held. Shift suppresses forwarding, consistent with the
        // selection bypass.
        if !self.mouse.is_dragging
            && self.raw_mode()
            && !self.modifiers.shift_key()
            && self
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::reports_mouse_motion)
        {
            if let Some(cell) = self.pixel_to_cell(pos)
                && self.mouse.last_forwarded_cell != Some(cell)
            {
                self.mouse.last_forwarded_cell = Some(cell);
                self.forward_mouse(MOUSE_BTN_HOVER, cell, true);
            }
            return;
        }

        if !self.mouse.is_dragging {
            return;
        }

        // Local selection drag. Pointer past the top/bottom edge of
        // the output area arms autoscroll (stepped from redraws so it
        // keeps scrolling while the pointer rests at the edge).
        self.mouse.autoscroll = self.autoscroll_demand(pos);
        let (cell, right_side) = self.pixel_to_cell_clamped(pos);
        if let Some(pane) = self.pane_mut() {
            let term = &mut pane.terminal;
            term.update_selection(cell.col, cell.row, right_side);
        }
        self.update_display();
        if self.mouse.autoscroll != 0 {
            self.step_drag_autoscroll();
        }
        self.request_redraw();
    }

    /// End whatever the mouse was in the middle of — a modal overlay
    /// is about to take the pointer, and the button's release will not
    /// be delivered here. A selection drag just stops; a drag being
    /// forwarded to a program gets the release it is owed, so the
    /// program is not left believing the button is still down.
    pub(super) fn end_mouse_drag(&mut self) {
        self.mouse.is_dragging = false;
        self.mouse.autoscroll = 0;
        if std::mem::take(&mut self.mouse.forwarding_drag)
            && let Some(cell) = self.mouse.last_forwarded_cell.take()
        {
            self.forward_mouse(MOUSE_BTN_LEFT, cell, false);
        }
    }

    pub(super) fn handle_mouse_input(&mut self, state: ElementState, button: MouseButton) {
        if !matches!(button, MouseButton::Left) {
            return;
        }
        if matches!(state, ElementState::Pressed) {
            let pos = self.mouse.last_cursor_pos;
            if self.press_on_chrome(pos) || self.press_before_the_pane(pos) {
                return;
            }
        }

        // A release on the panel with no drag behind it belongs to
        // nothing under the panel.
        if matches!(state, ElementState::Released) && !self.mouse.dragging() && {
            let pos = self.mouse.last_cursor_pos;
            self.on_sidebar(pos.x, pos.y)
        } {
            return;
        }

        // When the program requested mouse reporting (vim `mouse=a`,
        // htop, Claude Code), clicks belong to it — encode and forward.
        // Shift is the xterm-standard bypass: Shift+drag always makes a
        // local Flux selection regardless of what the program wants.
        let program_owns_mouse = self.raw_mode()
            && !self.modifiers.shift_key()
            && self
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::wants_mouse_reporting);
        if program_owns_mouse {
            self.forward_left_button(state);
            return;
        }

        match state {
            ElementState::Pressed => self.handle_mouse_pressed(),
            ElementState::Released => self.end_selection_drag(),
        }
    }

    /// The left button came up over the panes: the selection drag,
    /// if there was one, is over; a click with no drag selects the
    /// block under it.
    fn end_selection_drag(&mut self) {
        self.mouse.is_dragging = false;
        self.mouse.autoscroll = 0;
        // A drag that was being forwarded when its program
        // left the alt screen ends here too; left set, it
        // would swallow every later mouse move.
        self.mouse.forwarding_drag = false;
        self.mouse.last_forwarded_cell = None;
        self.maybe_select_block();
        // The drag is over: the pointer may be on the rail.
        self.aim_rail();
    }

    /// Draw the pointer as what it is over: a two-way arrow on the
    /// sidebar's edge (and for as long as it is dragged), the usual
    /// arrow elsewhere.
    pub(super) fn show_pointer_shape(&mut self) {
        let at = self.mouse.last_cursor_pos;
        // Not while text is being selected: that drag may cross the
        // edge, and is not about to take hold of it.
        let resize = self.mouse.sidebar_drag.is_some()
            || (self.mouse.in_window
                && !self.mouse.is_dragging
                && self.on_sidebar_edge(at.x, at.y));
        if resize != self.mouse.resize_pointer {
            self.mouse.resize_pointer = resize;
            if let Some(window) = &self.window {
                window.set_cursor(if resize {
                    winit::window::CursorIcon::ColResize
                } else {
                    winit::window::CursorIcon::Default
                });
            }
        }
    }

    /// Lines-per-tick the drag wants to autoscroll, from how far the
    /// pointer sits past the output area's top (positive, into
    /// history) or bottom (negative). Farther past the edge = faster.
    fn autoscroll_demand(&self, pos: PhysicalPosition<f64>) -> i32 {
        let Some(renderer) = self.renderer.as_ref() else {
            return 0;
        };
        let Some(term) = self.terminal() else {
            return 0;
        };
        let cell_h = f64::from(renderer.cell_metrics().height);
        let scale = f64::from(self.screen.scale);
        let pad_y = f64::from(self.config.window.padding_vertical) * scale;
        let top = pad_y;
        let bottom = pad_y + num::f64_from_usize(term.rows()) * cell_h;

        if pos.y < top {
            num::i32_from_f64(((top - pos.y) / cell_h).ceil()).min(5)
        } else if pos.y > bottom {
            -(num::i32_from_f64(((pos.y - bottom) / cell_h).ceil()).min(5))
        } else {
            0
        }
    }

    /// One throttled autoscroll step while a drag rests past the edge.
    /// Called from mouse-move and from redraw (which re-arms itself via
    /// `request_redraw`, so scrolling continues while the pointer is
    /// still).
    pub(super) fn step_drag_autoscroll(&mut self) {
        if !self.mouse.is_dragging || self.mouse.autoscroll == 0 {
            return;
        }
        let now = Instant::now();
        let due = self
            .mouse
            .last_autoscroll
            .is_none_or(|t| now.duration_since(t) >= AUTOSCROLL_TICK);
        if !due {
            // Keep frames coming so the next due tick fires.
            self.request_redraw();
            return;
        }
        self.mouse.last_autoscroll = Some(now);

        let lines = self.mouse.autoscroll;
        let (cell, right_side) = self.pixel_to_cell_clamped(self.mouse.last_cursor_pos);
        if let Some(pane) = self.pane_mut() {
            let term = &mut pane.terminal;
            term.scroll_lines(lines);
            // Re-pin the head to the edge cell — the content moved
            // beneath the pointer, extending the selection.
            term.update_selection(cell.col, cell.row, right_side);
        }
        self.update_display();
        self.request_redraw();
    }

    pub(super) fn clear_selection(&mut self) {
        let had = self
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_selection);
        if had {
            if let Some(pane) = self.pane_mut() {
                let term = &mut pane.terminal;
                term.clear_terminal_selection();
            }
            self.update_display();
            self.request_redraw();
        }
    }
}
