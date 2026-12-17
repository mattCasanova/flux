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

mod blocks;
mod divider;
mod guard;
mod menu;
mod place;
mod press;
mod report;

pub(super) use press::MULTI_CLICK_WINDOW;
pub(in crate::app) use press::Pressed;
use report::{MOUSE_BTN_HOVER, MOUSE_DRAG_FLAG};
pub(super) use report::{MOUSE_BTN_LEFT, MOUSE_BTN_WHEEL_DOWN, MOUSE_BTN_WHEEL_UP};

use flux_types::num;
use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};

use flux_types::CellPos;
use winit::window::CursorIcon;

use super::App;
/// Minimum interval between drag-autoscroll steps (per scrolled line).
const AUTOSCROLL_TICK: Duration = Duration::from_millis(30);

/// What the held left button is in the middle of. One button, so
/// one of these at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Drag {
    /// Nothing is being dragged.
    None,
    /// Text is being selected in a pane.
    Selecting,
    /// The press went to the program in the pane, which asked for
    /// the mouse: the moves and the release are its too.
    Forwarding,
    /// The sidebar's edge is held, to make it wider or narrower.
    SidebarEdge {
        /// The width it had when taken hold of.
        began_at: f32,
    },
    /// A divider between two split panes is held, to give one more
    /// room and the other less.
    Divider(flux_mux::Divider),
}

/// The pointer: where it is, what the held button is dragging, and
/// the run of clicks.
pub(crate) struct MouseState {
    /// When and where the last press of a run of clicks came, and what
    /// it landed on.
    last_click: Option<(Instant, PhysicalPosition<f64>, Pressed)>,
    click_count: u32,
    /// What the left button, if held, is dragging. Set only by
    /// `App::begin_drag`, which settles the drag it replaces.
    drag: Drag,
    pub(super) last_cursor_pos: PhysicalPosition<f64>,
    /// Lines-per-tick drag-autoscroll: positive = scrolling up into
    /// history (pointer above the output), negative = down, 0 = off.
    autoscroll: i32,
    last_autoscroll: Option<Instant>,
    /// Last cell a forwarded drag or hover event was sent for —
    /// dedupes the sub-cell motion spam.
    last_forwarded_cell: Option<CellPos>,
    /// The press that closed an overlay was consumed; the release
    /// that follows it must be too, or it would act as a click on
    /// whatever sits under the pointer.
    pub(super) swallow_release: bool,
    /// The shape the pointer was last drawn in.
    pub(super) pointer: CursorIcon,
    /// When and where a press last took a row of the completion menu
    /// or the history panel (or landed on either).
    pub(super) took_row: Option<(Instant, PhysicalPosition<f64>)>,
    /// When and where the pointer was when a press changed what lies
    /// under it: a click on one overlay that opened another, or a
    /// press on the sidebar that put another row where it pressed.
    /// For as long as a double-click lasts, and until the pointer
    /// moves away, presses there pick nothing and nothing there is
    /// hovered (see `guard.rs`).
    pub(super) click_guard: Option<(Instant, PhysicalPosition<f64>)>,
    /// The header (`TerminalState::header_at_row`) whose line the
    /// second press of the run under way put in the input box, and
    /// that line: a third press there takes it back (`press.rs`).
    pub(super) filled_from: Option<(i64, String)>,
    /// The pointer is over the window. `last_cursor_pos` goes stale
    /// once it leaves; nothing may be hovered from it then.
    pub(super) in_window: bool,
    /// Fractional scroll remainder from trackpad pixel deltas — whole
    /// lines are consumed per wheel event, the rest accumulates here.
    pub(super) scroll_accum: f32,
}

impl Default for MouseState {
    fn default() -> Self {
        Self {
            last_click: None,
            click_count: 0,
            drag: Drag::None,
            last_cursor_pos: PhysicalPosition::new(0.0, 0.0),
            autoscroll: 0,
            last_autoscroll: None,
            last_forwarded_cell: None,
            swallow_release: false,
            pointer: CursorIcon::Default,
            took_row: None,
            click_guard: None,
            filled_from: None,
            in_window: false,
            scroll_accum: 0.0,
        }
    }
}

impl MouseState {
    /// The left button is held on a drag begun in a pane: a
    /// selection, or one forwarded to the program there.
    pub(crate) const fn dragging(&self) -> bool {
        matches!(self.drag, Drag::Selecting | Drag::Forwarding)
    }

    /// The left button is held on a drag of any kind: begun in a
    /// pane, or on the sidebar's edge, or on a divider. While it is,
    /// the pointer lights no row of the sidebar and opens no rail.
    pub(crate) const fn in_a_drag(&self) -> bool {
        match self.drag {
            Drag::None => false,
            Drag::Selecting | Drag::Forwarding | Drag::SidebarEdge { .. } | Drag::Divider(_) => {
                true
            }
        }
    }

    /// What the left button, if held, is dragging.
    pub(crate) const fn drag(&self) -> Drag {
        self.drag
    }

    /// The sidebar's edge is let go of, if it was held: the width
    /// the sidebar had when it was taken hold of.
    pub(in crate::app) fn let_go_of_edge(&mut self) -> Option<f32> {
        let began_at = self.sidebar_drag()?;
        self.drag = Drag::None;
        Some(began_at)
    }

    /// The width the sidebar had when its edge was taken hold of,
    /// while the edge is held.
    pub(crate) const fn sidebar_drag(&self) -> Option<f32> {
        match self.drag {
            Drag::SidebarEdge { began_at } => Some(began_at),
            Drag::None | Drag::Selecting | Drag::Forwarding | Drag::Divider(_) => None,
        }
    }

    /// A drag in a pane is over, however it ended. True if it was
    /// one forwarded to the program there. A held sidebar edge is
    /// not a pane's drag, and stays held.
    pub(super) fn end_pane_drag(&mut self) -> bool {
        let was_forwarding = self.drag == Drag::Forwarding;
        if self.dragging() {
            self.drag = Drag::None;
        }
        self.autoscroll = 0;
        was_forwarding
    }
}

impl App {
    /// The left button went down on something that is dragged:
    /// `new` is under way from here. The one place a drag begins,
    /// so that a drag still under way (its release never came) is
    /// settled first. A held sidebar edge is let go, and the width
    /// it was dragged to is written to the config. A selection just
    /// stops where it was; the text stays selected. A drag being
    /// forwarded stops being forwarded, and the program is sent
    /// nothing for it here. A held divider is just let go: its ratio
    /// was kept as it moved, and the pointer is drawn again for what
    /// it is over now.
    pub(in crate::app) fn begin_drag(&mut self, new: Drag) {
        self.end_sidebar_drag();
        let was_divider = self.mouse.divider_drag().is_some();
        self.mouse.drag = new;
        if was_divider {
            self.show_pointer_shape();
        }
    }

    /// The window lost the keyboard, and the button's release may go
    /// with it: a held sidebar edge or divider is let go.
    pub(super) fn let_go_of_edges(&mut self) {
        self.end_sidebar_drag();
        self.cut_divider_drag_short();
    }

    pub(super) fn handle_mouse_moved(&mut self, pos: PhysicalPosition<f64>) {
        self.hover_under_pointer();
        self.aim_rail();
        // On the panel the pointer is the panel's: the program under
        // an open rail is not told of it. While a name is typed no
        // program is told of it anywhere.
        if self.sidebar.is_naming() || (!self.mouse.dragging() && self.on_sidebar(pos.x, pos.y)) {
            return;
        }

        // Forwarded drag: stream cell-granular drag events to the
        // program while the left button is held, if it asked for them.
        if self.mouse.drag() == Drag::Forwarding {
            let reports_drag = self
                .term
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
        if self.mouse.drag() != Drag::Selecting
            && self.term.raw_mode()
            && !self.modifiers.shift_key()
            && self
                .term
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

        if self.mouse.drag() != Drag::Selecting {
            return;
        }

        // Local selection drag. Pointer past the top/bottom edge of
        // the output area arms autoscroll (stepped from redraws so it
        // keeps scrolling while the pointer rests at the edge).
        self.mouse.autoscroll = self.autoscroll_demand(pos);
        let (cell, right_side) = self.pixel_to_cell_clamped(pos);
        if let Some(pane) = self.term.pane_mut() {
            let term = &mut pane.terminal;
            term.update_selection(cell.col, cell.row, right_side);
        }
        self.update_display();
        if self.mouse.autoscroll != 0 {
            self.step_drag_autoscroll();
        }
        self.view.request_redraw();
    }

    /// End whatever the mouse was in the middle of — a modal overlay
    /// is about to take the pointer, and the button's release will not
    /// be delivered here. A selection drag just stops; a drag being
    /// forwarded to a program gets the release it is owed, so the
    /// program is not left believing the button is still down.
    pub(super) fn end_mouse_drag(&mut self) {
        if self.mouse.end_pane_drag()
            && let Some(cell) = self.mouse.last_forwarded_cell.take()
        {
            self.forward_mouse(MOUSE_BTN_LEFT, cell, false);
        }
    }

    pub(super) fn handle_mouse_input(&mut self, state: ElementState, button: MouseButton) {
        if button == MouseButton::Right && state == ElementState::Pressed {
            return self.right_press();
        }
        if !matches!(button, MouseButton::Left) {
            return;
        }
        if matches!(state, ElementState::Pressed) {
            let pos = self.mouse.last_cursor_pos;
            if self.press_on_chrome(pos)
                || self.press_before_the_pane(pos)
                || self.press_on_divider()
            {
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
        // Shift is asked about at the press alone. The release goes
        // where its press went: to the program if the press was sent
        // to it (Shift held since or not), and never if it was not.
        let program_wants_mouse = self.term.raw_mode()
            && self
                .term
                .terminal()
                .is_some_and(flux_terminal::state::TerminalState::wants_mouse_reporting);
        match state {
            ElementState::Pressed if program_wants_mouse && !self.modifiers.shift_key() => {
                self.forward_left_press();
            }
            ElementState::Pressed => self.handle_mouse_pressed(),
            ElementState::Released
                if program_wants_mouse && self.mouse.drag() == Drag::Forwarding =>
            {
                self.forward_left_release();
            }
            ElementState::Released => self.end_selection_drag(),
        }
    }

    /// The left button came up over the panes: the selection drag,
    /// if there was one, is over; a click with no drag selects the
    /// block under it.
    fn end_selection_drag(&mut self) {
        // A drag that was being forwarded when its program left the
        // alt screen, or stopped asking for the mouse, ends here
        // too; left as it was, it would swallow every later mouse
        // move. The program is sent no release: it is not listening
        // for one.
        self.mouse.end_pane_drag();
        self.mouse.last_forwarded_cell = None;
        self.maybe_select_block();
        // The drag is over: the pointer may be on the rail.
        self.aim_rail();
    }

    /// Draw the pointer as what it is over: a two-way arrow on the
    /// sidebar's edge or a divider (and for as long as either is
    /// dragged), the usual arrow elsewhere.
    pub(super) fn show_pointer_shape(&mut self) {
        let shape = self.pointer_shape();
        if shape != self.mouse.pointer {
            self.mouse.pointer = shape;
            if let Some(window) = &self.view.window {
                window.set_cursor(shape);
            }
        }
    }

    /// The shape the pointer is to be drawn in: the first that fits
    /// of the sidebar's edge (held, or under the pointer), a divider
    /// (held, or under the pointer), and the arrow.
    fn pointer_shape(&self) -> CursorIcon {
        let at = self.mouse.last_cursor_pos;
        // Not while text is being selected or a divider is held: that
        // drag may cross the edge, and is not about to take hold of it.
        let resize = self.mouse.sidebar_drag().is_some()
            || (self.mouse.divider_drag().is_none()
                && self.mouse.in_window
                && self.mouse.drag() != Drag::Selecting
                && self.on_sidebar_edge(at.x, at.y));
        if resize {
            CursorIcon::ColResize
        } else if let Some(axis) = self.divider_pointer() {
            divider::pointer_for(axis)
        } else {
            CursorIcon::Default
        }
    }

    /// Lines-per-tick the drag wants to autoscroll, from how far the
    /// pointer sits past the output area's top (positive, into
    /// history) or bottom (negative). Farther past the edge = faster.
    fn autoscroll_demand(&self, pos: PhysicalPosition<f64>) -> i32 {
        let Some(renderer) = self.view.renderer.as_ref() else {
            return 0;
        };
        let Some(term) = self.term.terminal() else {
            return 0;
        };
        let cell_h = f64::from(renderer.cell_metrics().height);
        let scale = f64::from(self.view.screen.scale);
        let pad_y = f64::from(self.prefs.config.window.padding_vertical) * scale;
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
        if self.mouse.drag() != Drag::Selecting || self.mouse.autoscroll == 0 {
            return;
        }
        let now = self.now();
        let due = self
            .mouse
            .last_autoscroll
            .is_none_or(|t| now.duration_since(t) >= AUTOSCROLL_TICK);
        if !due {
            // Keep frames coming so the next due tick fires.
            self.view.request_redraw();
            return;
        }
        self.mouse.last_autoscroll = Some(now);

        let lines = self.mouse.autoscroll;
        let (cell, right_side) = self.pixel_to_cell_clamped(self.mouse.last_cursor_pos);
        if let Some(pane) = self.term.pane_mut() {
            let term = &mut pane.terminal;
            term.scroll_lines(lines);
            // Re-pin the head to the edge cell — the content moved
            // beneath the pointer, extending the selection.
            term.update_selection(cell.col, cell.row, right_side);
        }
        self.update_display();
        self.view.request_redraw();
    }

    pub(super) fn clear_selection(&mut self) {
        let had = self
            .term
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::has_selection);
        if had {
            if let Some(pane) = self.term.pane_mut() {
                let term = &mut pane.terminal;
                term.clear_terminal_selection();
            }
            self.update_display();
            self.view.request_redraw();
        }
    }
}
