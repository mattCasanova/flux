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

use flux_types::num;
use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};

use flux_terminal::state::SelectMode;
use flux_types::CellPos;

use super::{App, PopupState};

const MULTI_CLICK_WINDOW: Duration = Duration::from_millis(500);
/// How far either side of the sidebar's edge, in points, a press
/// still takes hold of it.
const SIDEBAR_EDGE_REACH_PT: f32 = 3.0;

const MULTI_CLICK_DIST_PX: f64 = 5.0;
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

/// xterm mouse protocol button codes.
pub(super) const MOUSE_BTN_LEFT: u8 = 0;
pub(super) const MOUSE_BTN_WHEEL_UP: u8 = 64;
pub(super) const MOUSE_BTN_WHEEL_DOWN: u8 = 65;
const MOUSE_DRAG_FLAG: u8 = 32;
/// "No button" + motion flag — hover events for DECSET 1003 tracking.
const MOUSE_BTN_HOVER: u8 = 3 + MOUSE_DRAG_FLAG;

/// SGR encoding (DECSET 1006): `\x1b[<btn;col;row(M|m)`, 1-based cells.
fn encode_sgr(button: u8, cell: CellPos, pressed: bool) -> Vec<u8> {
    format!(
        "\x1b[<{};{};{}{}",
        button,
        cell.col + 1,
        cell.row + 1,
        if pressed { 'M' } else { 'm' }
    )
    .into_bytes()
}

/// Legacy X10 encoding: `\x1b[M` + three bytes offset by 32. Cells past
/// 223 can't be encoded — return None and drop the event.
fn encode_legacy(button: u8, cell: CellPos, pressed: bool) -> Option<Vec<u8>> {
    // Legacy has no per-button release — releases are always button 3.
    let b = if pressed { button } else { 3 };
    let cx = cell.col + 1 + 32;
    let cy = cell.row + 1 + 32;
    if cx > 255 || cy > 255 {
        return None;
    }
    Some(vec![
        0x1b,
        b'[',
        b'M',
        32 + b,
        num::u8_from_usize(cx),
        num::u8_from_usize(cy),
    ])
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

    /// A press on the sidebar or its toggle: switch or close a tab,
    /// show or hide the panel. Checked first, in every mode (the
    /// panel sits outside the grid, so nothing below cares). True
    /// when the press was taken. Chrome clicks are whole clicks:
    /// their release must not land on the pane as a click of its
    /// own.
    fn press_on_chrome(&mut self, pos: PhysicalPosition<f64>) -> bool {
        if self.sidebar_toggle_at_pixel(pos.x, pos.y) {
            self.mouse.swallow_release = true;
            self.toggle_sidebar();
            return true;
        }
        if let Some(index) = self.tab_close_at_pixel(pos.x, pos.y) {
            self.mouse.swallow_release = true;
            self.close_tab_at(index);
            return true;
        }
        if let Some(index) = self.tab_at_pixel(pos.x, pos.y) {
            self.mouse.swallow_release = true;
            self.select_tab(index);
            return true;
        }
        // The blank of the panel is still the panel: the press
        // is not a click on the pane an open rail covers.
        if self.on_sidebar(pos.x, pos.y) {
            self.mouse.swallow_release = true;
            return true;
        }
        false
    }

    /// A press over the panes that is not a click in one: on a row
    /// of the completion menu or the history panel, Cmd+click on a
    /// link, or the second press of a double-click whose first took
    /// such a row. True when the press was taken. Otherwise the pane
    /// under the pointer has the focus on return, and the press
    /// goes on as a click in it.
    fn press_before_the_pane(&mut self, pos: PhysicalPosition<f64>) -> bool {
        // The second press of a double-click whose first took a
        // row: the row is gone from under the pointer, and the
        // pane now there was not what was clicked.
        let now = Instant::now();
        if self.mouse.took_row.take().is_some_and(|(at, was)| {
            now.duration_since(at) < MULTI_CLICK_WINDOW
                && (was.x - pos.x).abs() < MULTI_CLICK_DIST_PX
                && (was.y - pos.y).abs() < MULTI_CLICK_DIST_PX
        }) {
            self.mouse.swallow_release = true;
            return true;
        }
        // Under the sidebar's check: an open rail lies over these.
        if self.click_on_menu_or_history(num::f32_from_f64(pos.x), num::f32_from_f64(pos.y)) {
            self.mouse.swallow_release = true;
            self.mouse.took_row = Some((now, pos));
            return true;
        }
        // Clicking another pane focuses it; the click continues as a
        // click in that pane.
        if let Some(id) = self.pane_at_pixel(pos)
            && self.mux.focused_pane().map(|p| p.id) != Some(id)
        {
            self.focus_pane(id);
        }
        // Cmd+click opens the link under the pointer. It is
        // Flux's own, like Shift+drag: a program that asked for
        // the mouse does not see it.
        if self.modifiers.super_key() && self.open_link_under_pointer() {
            self.mouse.swallow_release = true;
            return true;
        }
        false
    }

    /// Send a press or release of the left button to the program
    /// that asked for the mouse.
    fn forward_left_button(&mut self, state: ElementState) {
        let cell = self.pixel_to_cell(self.mouse.last_cursor_pos);
        match state {
            ElementState::Pressed => {
                let Some(cell) = cell else { return };
                self.mouse.forwarding_drag = true;
                self.mouse.last_forwarded_cell = Some(cell);
                self.forward_mouse(MOUSE_BTN_LEFT, cell, true);
            }
            ElementState::Released => {
                // A press the program was sent is owed its
                // release wherever the pointer has got to: off
                // the grid, at the last cell it was told of.
                let was_down = std::mem::take(&mut self.mouse.forwarding_drag);
                let cell = match (cell, self.mouse.last_forwarded_cell.take()) {
                    (Some(cell), _) => Some(cell),
                    (None, last) if was_down => last,
                    (None, _) => None,
                };
                if let Some(cell) = cell {
                    self.forward_mouse(MOUSE_BTN_LEFT, cell, false);
                }
                // The drag is over: the pointer may be on the rail.
                self.aim_rail();
            }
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

    // ---- dragging the sidebar's edge ----

    /// Is (`x`, `y`) on the sidebar's right edge, where a drag makes
    /// it wider or narrower? Only the full panel has such an edge:
    /// the rail is as wide as its icons.
    pub(super) fn on_sidebar_edge(&self, x: f64, y: f64) -> bool {
        if !self.sidebar_visible || self.sidebar_rail || self.overlay_open() {
            return false;
        }
        let edge = f64::from(self.sidebar_width_px());
        let reach = f64::from(SIDEBAR_EDGE_REACH_PT * self.screen.scale);
        (x - edge).abs() <= reach && y >= f64::from(self.titlebar_height_px())
    }

    /// A press or release of the left button, for the sidebar's
    /// edge: a press on it starts a drag, and the release ends one,
    /// writing the new width to the config. True if the event was
    /// the edge's.
    pub(super) fn sidebar_edge_button(&mut self, state: ElementState, button: MouseButton) -> bool {
        if button != MouseButton::Left {
            return false;
        }
        let at = self.mouse.last_cursor_pos;
        match state {
            ElementState::Pressed if self.mouse.in_window && self.on_sidebar_edge(at.x, at.y) => {
                self.mouse.sidebar_drag = Some(self.config.sidebar.width);
                true
            }
            ElementState::Released if self.mouse.sidebar_drag.is_some() => {
                self.end_sidebar_drag();
                true
            }
            _ => false,
        }
    }

    /// Let go of the sidebar's edge, if it is held: the width it was
    /// dragged to is written to the config. Also for when the drag
    /// can no longer go on (the sidebar was hidden or made a rail,
    /// something opened over the window, the window lost the
    /// keyboard and with it, perhaps, the button's release).
    #[expect(
        clippy::float_cmp,
        reason = "asks whether the drag left the stored width as it found it; both are the same stored number or they are not"
    )]
    pub(crate) fn end_sidebar_drag(&mut self) {
        let Some(began_at) = self.mouse.sidebar_drag.take() else {
            return;
        };
        let width = self.config.sidebar.width;
        if width != began_at {
            // Through the settings' own path: the window already has
            // the width; this writes it to the file.
            self.apply_setting(&crate::settings::Change {
                setting: crate::settings::Setting::SidebarWidth,
                value: crate::settings::Value::Float(f64::from(width)),
            });
        }
        self.show_pointer_shape();
    }

    /// The pointer moved while the sidebar's edge is held: the
    /// sidebar is as wide as where the pointer is, in whole points
    /// and within the widths the settings page allows. False, and
    /// the drag is over, if there is no longer an edge to hold.
    #[expect(
        clippy::float_cmp,
        reason = "the width is in whole points; this asks whether it is the one already stored"
    )]
    pub(super) fn drag_sidebar_edge(&mut self, x: f64) -> bool {
        if !self.sidebar_visible || self.sidebar_rail || self.overlay_open() {
            self.end_sidebar_drag();
            return false;
        }
        let (least, most) = crate::settings::SIDEBAR_WIDTH_RANGE;
        let width = num::f32_from_f64(
            (x / f64::from(self.screen.scale))
                .round()
                .clamp(least, most),
        );
        if width != self.config.sidebar.width {
            self.config.sidebar.width = width;
            self.relayout_everything();
            self.request_redraw();
        }
        true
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

    /// A press on the completion menu or the history panel: on a
    /// row, it takes that row (the name is filled in; the command is
    /// put in the input box to edit or run). Anywhere else on either
    /// it does nothing, and is not a click on the pane underneath.
    /// False if the press was on neither.
    fn click_on_menu_or_history(&mut self, x: f32, y: f32) -> bool {
        let Some(renderer) = &self.renderer else {
            return false;
        };
        let inside = |rect: flux_types::Rect| {
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
        };
        if matches!(self.popup, PopupState::Autocomplete) {
            if let Some(row) = renderer.autocomplete_row_at(x, y) {
                let index = self.menu_first + row;
                if self.autocomplete.select(index) {
                    self.commit_autocomplete_selection();
                } else {
                    log::error!("the completion menu drew row {index}, which it does not have");
                }
                return true;
            }
            let on_menu = renderer.autocomplete_rect().is_some_and(inside)
                || renderer.autocomplete_detail_rect().is_some_and(inside);
            if on_menu {
                return true;
            }
        }
        if !renderer.history_panel_rect().is_some_and(inside) {
            return false;
        }
        let row = renderer.history_rows().and_then(|(top, row_h, count)| {
            let row = ((y - top) / row_h).floor();
            (y >= top && num::usize_from_f32(row) < count).then_some(num::usize_from_f32(row))
        });
        if let Some(row) = row {
            let taken = self.history_shown.get(row).copied().is_some_and(|place| {
                self.input_mut()
                    .is_some_and(|editor| editor.take_from_history(place))
            });
            if !taken {
                log::error!("the history panel drew row {row}, which has no command to take");
            }
            self.update_input_display();
            self.request_redraw();
        }
        true
    }

    /// Note a press at `pos` and which it is of a run: the second of
    /// a double-click, the third of a triple. A press is one of a
    /// run when it lands on the same spot within the double-click
    /// window.
    fn count_click(&mut self, pos: PhysicalPosition<f64>) {
        let now = Instant::now();
        let is_repeat = self
            .mouse
            .last_click_at
            .is_some_and(|t| now.duration_since(t) < MULTI_CLICK_WINDOW)
            && self.mouse.last_click_pos.is_some_and(|p| {
                (p.x - pos.x).abs() < MULTI_CLICK_DIST_PX
                    && (p.y - pos.y).abs() < MULTI_CLICK_DIST_PX
            });
        self.mouse.click_count = if is_repeat {
            // 4th click wraps back to a fresh single click.
            if self.mouse.click_count >= 3 {
                1
            } else {
                self.mouse.click_count + 1
            }
        } else {
            1
        };
        self.mouse.last_click_at = Some(now);
        self.mouse.last_click_pos = Some(pos);
    }

    fn handle_mouse_pressed(&mut self) {
        let pos = self.mouse.last_cursor_pos;

        self.count_click(pos);
        self.mouse.is_dragging = true;

        let Some(cell) = self.pixel_to_cell(pos) else {
            // Click outside the output area (input bar, blank anchor
            // space) clears any existing selection.
            self.clear_selection();
            return;
        };
        let right_side = self.pointer_in_right_half(pos);

        // Double-click on a block HEADER loads its command into the
        // input bar for re-run. Elsewhere, double-click keeps its
        // word-select meaning.
        if self.mouse.click_count == 2
            && !self.raw_mode()
            && let Some(command) = self
                .terminal()
                .and_then(|t| t.block_command_at_row(cell.row))
        {
            if let Some(editor) = self.input_mut() {
                editor.clear();
                editor.insert_str(&command);
            }
            self.update_input_display();
            self.request_redraw();
            return;
        }

        let base_mode = match self.mouse.click_count {
            2 => SelectMode::Word,
            3 => SelectMode::Line,
            _ => SelectMode::Char,
        };
        let mode = if self.modifiers.alt_key() {
            SelectMode::Block
        } else {
            base_mode
        };

        let shift = self.modifiers.shift_key();
        if let Some(pane) = self.pane_mut() {
            let term = &mut pane.terminal;
            if shift && term.has_selection() {
                term.update_selection(cell.col, cell.row, right_side);
            } else {
                term.start_selection(mode, cell.col, cell.row, right_side);
            }
        }
        self.update_display();
        self.request_redraw();
    }

    /// A plain single click (no drag): select the block under the
    /// pointer — the whole block highlights, Warp-style — or clear the
    /// highlight when the click landed on no block. Anything that
    /// selected text is a selection, not a click.
    fn maybe_select_block(&mut self) {
        if self.raw_mode() || self.mouse.click_count != 1 {
            return;
        }
        let selected_text = self
            .terminal()
            .is_some_and(|t| t.selection_text().is_some());
        if selected_text {
            return;
        }
        let cell = self.pixel_to_cell(self.mouse.last_cursor_pos);
        let changed = match (cell, self.pane_mut()) {
            (Some(cell), Some(pane)) => {
                if pane.terminal.select_block_at_row(cell.row) {
                    true
                } else {
                    let had = pane.terminal.has_block_selection();
                    pane.terminal.clear_block_selection();
                    had
                }
            }
            (None, Some(pane)) => {
                let had = pane.terminal.has_block_selection();
                pane.terminal.clear_block_selection();
                had
            }
            _ => false,
        };
        if changed {
            self.update_display();
            self.request_redraw();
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

    /// The focused pane's viewport, cell metrics, and bottom-anchor
    /// shift — everything pixel→cell mapping needs.
    fn focused_pane_geometry(&self) -> Option<(flux_types::Rect, f64, f64, usize, usize, usize)> {
        let renderer = self.renderer.as_ref()?;
        let pane = self.mux.focused_pane()?;
        let m = renderer.cell_metrics();
        Some((
            pane.viewport,
            f64::from(m.width),
            f64::from(m.height),
            renderer.pane_y_shift_rows(pane.id),
            pane.terminal.cols(),
            pane.terminal.rows(),
        ))
    }

    /// Which pane of the current tab a pixel lands in, if any.
    pub(super) fn pane_at_pixel(&self, pos: PhysicalPosition<f64>) -> Option<u64> {
        let tab = self.mux.focused_tab()?;
        tab.visible_panes().into_iter().find_map(|p| {
            let r = p.viewport;
            let inside = pos.x >= f64::from(r.x)
                && pos.x < f64::from(r.x + r.width)
                && pos.y >= f64::from(r.y)
                && pos.y < f64::from(r.y + r.height);
            inside.then_some(p.id)
        })
    }

    /// Map a physical pixel position to a cell of the FOCUSED pane's
    /// grid. Returns `None` outside that pane (padding, other panes,
    /// bottom-anchor blank space above the output, the input bar).
    pub(super) fn pixel_to_cell(&self, pos: PhysicalPosition<f64>) -> Option<CellPos> {
        let (vp, cell_w, cell_h, y_shift_rows, cols, rows) = self.focused_pane_geometry()?;

        let x = pos.x - f64::from(vp.x);
        let y = pos.y - f64::from(vp.y);
        if x < 0.0 || y < 0.0 || x >= f64::from(vp.width) || y >= f64::from(vp.height) {
            return None;
        }

        let col = num::usize_from_f64(x / cell_w);
        let visual_row = num::usize_from_f64(y / cell_h);

        // Undo the bottom-anchor shift: visual row N shows grid row
        // N - y_shift_rows. Clicks in the blank space above the output
        // have no grid cell.
        let row = visual_row.checked_sub(y_shift_rows)?;

        if row >= rows || col >= cols {
            return None;
        }
        Some(CellPos { col, row })
    }

    /// Like `pixel_to_cell`, but clamps to the nearest edge cell so a
    /// drag past the boundary keeps extending the selection. Also
    /// reports which half of the cell the pointer is in.
    fn pixel_to_cell_clamped(&self, pos: PhysicalPosition<f64>) -> (CellPos, bool) {
        let (vp, cell_w, cell_h, y_shift_rows, cols, rows) =
            self.focused_pane_geometry().unwrap_or((
                flux_types::Rect::new(0.0, 0.0, 0.0, 0.0),
                8.0,
                16.0,
                0,
                1,
                1,
            ));

        let x = (pos.x - f64::from(vp.x)).max(0.0);
        let y = (pos.y - f64::from(vp.y)).max(0.0);
        let col = num::usize_from_f64(x / cell_w).min(cols.saturating_sub(1));
        let visual_row = num::usize_from_f64(y / cell_h);
        let row = visual_row
            .saturating_sub(y_shift_rows)
            .min(rows.saturating_sub(1));
        let right_side = (x / cell_w).fract() >= 0.5;
        (CellPos { col, row }, right_side)
    }

    fn pointer_in_right_half(&self, pos: PhysicalPosition<f64>) -> bool {
        self.pixel_to_cell_clamped(pos).1
    }

    /// Encode one mouse event in the program's requested protocol and
    /// write it to the PTY.
    pub(super) fn forward_mouse(&mut self, button: u8, cell: CellPos, pressed: bool) {
        let sgr = self
            .terminal()
            .is_some_and(flux_terminal::state::TerminalState::sgr_mouse);
        let bytes = if sgr {
            Some(encode_sgr(button, cell, pressed))
        } else {
            encode_legacy(button, cell, pressed)
        };
        if let Some(bytes) = bytes
            && let Some(pane) = self.pane_mut()
        {
            pane.send(&bytes);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sgr_press_release_and_wheel() {
        let cell = CellPos { col: 4, row: 9 };
        assert_eq!(
            encode_sgr(MOUSE_BTN_LEFT, cell, true),
            b"\x1b[<0;5;10M".to_vec()
        );
        assert_eq!(
            encode_sgr(MOUSE_BTN_LEFT, cell, false),
            b"\x1b[<0;5;10m".to_vec()
        );
        assert_eq!(
            encode_sgr(MOUSE_BTN_WHEEL_UP, cell, true),
            b"\x1b[<64;5;10M".to_vec()
        );
    }

    #[test]
    fn legacy_encoding_offsets_by_32() {
        let cell = CellPos { col: 0, row: 0 };
        // press left: btn 32+0, col 33, row 33
        assert_eq!(
            encode_legacy(MOUSE_BTN_LEFT, cell, true),
            Some(vec![0x1b, b'[', b'M', 32, 33, 33])
        );
        // release is always button 3 in legacy
        assert_eq!(
            encode_legacy(MOUSE_BTN_LEFT, cell, false),
            Some(vec![0x1b, b'[', b'M', 35, 33, 33])
        );
    }

    #[test]
    fn legacy_encoding_drops_far_cells() {
        let cell = CellPos { col: 300, row: 0 };
        assert_eq!(encode_legacy(MOUSE_BTN_LEFT, cell, true), None);
    }
}
