//! Scrollback viewport control — mouse wheel and keyboard scrolling,
//! the block steps, and clearing the pane.
//!
//! Cooked mode only: alt-screen programs (vim, less) own their own
//! viewport and receive scroll keys directly, so raw mode never routes
//! here. Alacritty keeps the viewport stable when new output lands
//! while scrolled up (the offset grows internally), so there is no
//! snap-back gate on the output path — only an explicit snap when the
//! user submits a command.

use flux_types::num;
use winit::event::MouseScrollDelta;

use super::App;

impl App {
    /// The whole lines the wheel moved, up more than 0; `None` while
    /// it has moved less than one. Both delta kinds accumulate
    /// fractionally: trackpads emit many sub-line pixel deltas, and
    /// some mice report half-line ticks. Whole lines are consumed; the
    /// remainder carries to the next event so slow scrolling still
    /// moves. The one road for a shell and the changes column.
    pub(super) fn wheel_lines(&mut self, delta: MouseScrollDelta) -> Option<i32> {
        let cell_h = self
            .view
            .renderer
            .as_ref()
            .map_or(16.0, |r| r.cell_metrics().height);
        let lines = match delta {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(pos) => num::f32_from_f64(pos.y) / cell_h,
        };
        self.mouse.scroll_accum += lines;
        let whole = self.mouse.scroll_accum.trunc();
        if whole == 0.0 {
            return None;
        }
        self.mouse.scroll_accum -= whole;
        Some(num::i32_from_f32(whole))
    }

    pub(super) fn handle_mouse_wheel(&mut self, delta: MouseScrollDelta) {
        let Some(n) = self.wheel_lines(delta) else {
            return;
        };

        if self.term.raw_mode() {
            // Alt screen has no scrollback. The standard behaviors:
            // programs that requested mouse reporting (Claude Code,
            // htop, vim mouse=a) get real wheel events in their
            // protocol; otherwise translate the wheel into arrow keys
            // (DECSET 1007 alternate-scroll) so vim / less scroll
            // their own content.
            let (wants_mouse, alt_scroll, app_cursor) = match self.term.terminal() {
                Some(t) => (
                    t.wants_mouse_reporting(),
                    t.alternate_scroll(),
                    t.app_cursor_keys(),
                ),
                None => return,
            };

            if wants_mouse {
                use super::mouse::{MOUSE_BTN_WHEEL_DOWN, MOUSE_BTN_WHEEL_UP};
                let Some(cell) = self.pixel_to_cell(self.mouse.last_cursor_pos) else {
                    return;
                };
                let button = if n > 0 {
                    MOUSE_BTN_WHEEL_UP
                } else {
                    MOUSE_BTN_WHEEL_DOWN
                };
                for _ in 0..n.unsigned_abs() {
                    self.forward_mouse(button, cell, true);
                }
                return;
            }

            if !alt_scroll {
                return;
            }
            let seq: &[u8] = match (app_cursor, n > 0) {
                (true, true) => b"\x1bOA",
                (true, false) => b"\x1bOB",
                (false, true) => b"\x1b[A",
                (false, false) => b"\x1b[B",
            };
            let now = self.now();
            if let Some(pane) = self.term.pane_mut() {
                for _ in 0..n.unsigned_abs() {
                    if !pane.send(seq, now) {
                        break;
                    }
                }
            }
            return;
        }

        self.scroll_terminal(n);
    }

    /// Scroll the output viewport by `lines` (positive = into history)
    /// and refresh the grid. Selections survive: they're anchored to
    /// content, not viewport rows.
    pub(super) fn scroll_terminal(&mut self, lines: i32) {
        let Some(pane) = self.term.pane_mut() else {
            return;
        };
        pane.terminal.scroll_lines(lines);
        self.update_display();
        self.view.request_redraw();
    }

    pub(super) fn scroll_page(&mut self, up: bool) {
        let Some(pane) = self.term.pane_mut() else {
            return;
        };
        if up {
            pane.terminal.scroll_page_up();
        } else {
            pane.terminal.scroll_page_down();
        }
        self.update_display();
        self.view.request_redraw();
    }

    /// Jump back to the live tail. Called when the user submits a
    /// command while scrolled up — the standard "typing returns you to
    /// the present" behavior.
    pub(super) fn snap_to_bottom(&mut self) {
        let Some(pane) = self.term.pane_mut() else {
            return;
        };
        if pane.terminal.display_offset() > 0 {
            pane.terminal.scroll_to_bottom();
            self.update_display();
        }
    }

    /// Move the block selection up/down (`prev_block` / `next_block`): the
    /// highlight steps to the previous / next block and scrolls it
    /// into view — Warp's block-cursor feel.
    pub(super) fn step_block_selection(&mut self, step: i32) {
        let moved = self
            .term
            .pane_mut()
            .is_some_and(|pane| pane.terminal.select_block_step(step));
        if moved {
            self.update_display();
            self.view.request_redraw();
        }
    }

    /// Wipe the focused pane's scrollback and finished blocks, and
    /// keep its prompt and what is typed in the input box
    /// (`clear_pane`). Nothing is sent to the shell. While a program
    /// has the pane, or no prompt is marked, nothing is cleared, and
    /// the terminal logs why.
    pub(super) fn clear_pane(&mut self) {
        let Some(pane) = self.term.pane_mut() else {
            log::warn!("clear_pane: there is no pane in front to clear");
            return;
        };
        if pane.terminal.clear_to_prompt() {
            self.update_display();
            // An accessibility client reads the screen where a
            // program has the keys: a plain shell's pane, cleared
            // from the palette, has changed with no output to say so.
            self.access.mark_changed();
            self.view.request_redraw();
        }
    }
}
