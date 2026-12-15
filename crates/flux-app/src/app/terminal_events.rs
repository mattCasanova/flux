//! PTY output processing + alt-screen detection.
//!
//! `process_pty_output` drains bytes from the PTY into the terminal
//! state each time a `user_event` wakeup fires, then forwards any
//! shell-generated responses (title changes, `PtyWrite` replies) back
//! out. `sync_raw_mode` watches for alt-screen transitions (vim / less
//! / htop / fzf) and reconfigures the renderer chrome accordingly.

use flux_terminal::pty::PtyEvent;
use flux_terminal::state::TermEvent;

use super::App;

impl App {
    /// Process pending PTY output through `alacritty_terminal` — for
    /// EVERY pane, not just the focused one, so a build running in a
    /// background tab keeps flowing (and its channel doesn't grow
    /// without bound). Only the focused pane triggers a repaint.
    pub(super) fn process_pty_output(&mut self) {
        let mut focused_dirty = false;
        let mut any_title = false;
        let mut exited_panes: Vec<u64> = Vec::new();
        // A shell reported a new folder: the saved layout is stale.
        let mut folder_changed = false;
        // A shell said anew what it can run: what is typed may be
        // painted differently now.
        let mut names_changed = false;
        let focused_id = self.mux.focused_pane().map(|pane| pane.id);
        let current_tab = self.mux.current_tab;
        let mut bells: Vec<usize> = Vec::new();

        for (tab_idx, pane) in self.mux.all_panes_mut() {
            let mut dirty = false;
            for event in pane.pty.read_events() {
                match event {
                    PtyEvent::Output(bytes) => {
                        let folder = pane.terminal.cwd().map(std::path::Path::to_path_buf);
                        pane.terminal.process_bytes(&bytes);
                        folder_changed |= pane.terminal.cwd() != folder.as_deref();
                        names_changed |= pane.terminal.take_shell_names_changed();
                        pane.note_output(std::time::Instant::now());
                        dirty = true;
                    }
                    PtyEvent::Exited => {
                        exited_panes.push(pane.id);
                    }
                }
            }
            if !dirty {
                continue;
            }
            // Any pane of the current tab is on screen.
            if tab_idx == current_tab {
                focused_dirty = true;
            }
            for event in pane.terminal.drain_events() {
                match event {
                    TermEvent::PtyWrite(text) => {
                        pane.reply(text.as_bytes());
                    }
                    TermEvent::Title(title) => {
                        // Every pane keeps its own title; the tab and
                        // window show the focused pane's.
                        // A title is the running program's own only
                        // if it comes once the command is under way.
                        // Shells set one as a command starts (fish and
                        // oh-my-zsh write the command line there), and
                        // titles are read after the whole batch, so the
                        // order within it is not known: a title within
                        // a moment of the start is taken for the
                        // shell's.
                        pane.command_title = pane
                            .terminal
                            .last_command()
                            .filter(|running| {
                                running.finished.is_none()
                                    && pane.terminal.is_executing()
                                    && running.started.elapsed() >= flux_mux::TITLE_SETTLE
                                    && !title.is_empty()
                            })
                            .map(|running| (title.clone(), running.started))
                            .or_else(|| {
                                // An earlier title of this command
                                // stands until the program changes it.
                                pane.command_title.take().filter(|_| !title.is_empty())
                            });
                        pane.title = (!title.is_empty()).then_some(title);
                        if Some(pane.id) == focused_id {
                            any_title = true;
                        }
                    }
                    TermEvent::Bell => bells.push(tab_idx),
                }
            }
        }
        // Sidebar news: bells and finished commands in background tabs.
        for tab_idx in bells {
            self.mux.note_bell(tab_idx);
        }
        self.mux.track_activity();

        for pane_id in exited_panes {
            self.close_tab_with_pane(pane_id);
        }

        if any_title {
            self.apply_focused_title();
        }
        if folder_changed {
            self.session_changed();
        }
        // Running dots / cwd / titles live in the sidebar — refresh
        // (change-detected, so floods are cheap).
        self.update_sidebar();

        if focused_dirty {
            // Raw-mode state can change on any PTY output (vim enters alt
            // screen on launch, fzf flips termios, etc.). Re-check before
            // rendering the next frame.
            self.sync_raw_mode();

            // A command starting or finishing moves the cursor between
            // the input bar and the program: redraw the bars.
            let wanted = self
                .mux
                .focused_pane()
                .is_some_and(|pane| super::display::bar_cursor(pane, true).is_some());
            // So do a new folder and new names: what is typed there
            // is painted by them.
            if wanted != self.bar_cursor_drawn || folder_changed || names_changed {
                self.update_input_display();
            }

            // Selections are content-anchored (alacritty's model), so
            // new output does NOT invalidate them — alacritty rotates
            // the anchors with the scrollback and drops the selection
            // itself if the content scrolls out of history.
            self.update_display();
        }
    }

    /// Detect whether a full-screen program is on the other end of the PTY
    /// and, if the state just changed, resize the grid and toggle chrome.
    ///
    /// Uses `TermMode::ALT_SCREEN` as the sole signal — vim, less, man, htop,
    /// tmux, fzf (default) and top all set the alt-screen bit. We deliberately
    /// do NOT check termios here: every interactive shell (zsh zle, bash
    /// readline, fish) keeps the PTY in termios-raw mode whenever it's ready
    /// for input, so `tcgetattr` is a false-positive trap — it fires as soon
    /// as the shell prints its first prompt. Password prompts and other
    /// termios-only raw-mode programs that skip alt-screen are a follow-up
    /// (tracked separately).
    pub(super) fn sync_raw_mode(&mut self) {
        let Some(terminal) = self.terminal() else {
            return;
        };
        let raw = terminal.is_alt_screen();
        if raw == self.was_raw_mode {
            return;
        }
        self.was_raw_mode = raw;
        log::info!("Raw mode (focused pane alt screen): {raw}");

        // The grid contents are about to be swapped wholesale (entering
        // or leaving the alt screen) — any selection now points at the
        // wrong content.
        self.clear_selection();

        // Chrome is per-pane: update_input_display notices the pane's
        // alt transition (chrome_dirty), relayouts JUST that pane, and
        // rebuilds the bars. Bottom-anchor and cursor visibility are
        // decided per pane per frame in update_display.
        self.update_input_display();
    }
}
