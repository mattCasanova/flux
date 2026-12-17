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
        let mut news = PtyNews::default();
        let now = self.now();
        let mut focused_dirty = false;
        let mut any_title = false;
        let mut bells: Vec<usize> = Vec::new();
        let front_id = self.term.shell_in_front().map(|pane| pane.id);
        let current_tab = self.term.mux.current_tab;

        for (tab_idx, pane) in self.term.mux.all_panes_mut() {
            if !read_output(pane, &mut news, now) {
                continue;
            }
            // Any pane of the current tab is on screen.
            if tab_idx == current_tab {
                focused_dirty = true;
            }
            let mut clipboard_asks = Vec::new();
            for event in pane.terminal.drain_events() {
                match event {
                    TermEvent::PtyWrite(text) => {
                        pane.reply(text.as_bytes());
                    }
                    TermEvent::Title(title) => {
                        take_title(pane, title, now);
                        if Some(pane.id) == front_id {
                            any_title = true;
                        }
                    }
                    TermEvent::Bell => bells.push(tab_idx),
                    TermEvent::Clipboard(ask) => clipboard_asks.push(ask),
                }
            }
            let allowed = self.prefs.config.terminal.osc52_write;
            super::clipboard::programs_asked(pane, clipboard_asks, allowed, &mut self.desktop, now);
        }
        // A shell that has ended has no later moment for a clipboard
        // write of its pane that waits: it is carried out now.
        for (_, pane) in self.term.mux.all_panes_mut() {
            if news.exited_panes.contains(&pane.id) {
                super::clipboard::last_write_of_a_pane_that_ended(pane, &mut self.desktop);
            }
        }
        // Sidebar news: bells and finished commands in background tabs.
        for tab_idx in bells {
            self.term.mux.note_bell(tab_idx);
        }
        let ended = self.term.mux.track_activity();

        for pane_id in news.exited_panes {
            self.close_tab_with_pane(pane_id);
        }
        self.ask_git_after_output(&ended, &news.moved);

        if any_title {
            self.apply_focused_title();
        }
        if news.folder_changed {
            let now = self.now();
            self.term.session_changed(now);
        }
        // Running dots / cwd / titles live in the sidebar — refresh
        // (change-detected, so floods are cheap).
        self.update_sidebar();
        // A question about what is running follows what is running.
        self.recount_quit_question();

        if focused_dirty {
            self.redraw_after_output(news.folder_changed || news.names_changed);
        }
    }

    /// Draw the current tab again after output in one of its panes.
    /// `typed_stale`: a new folder or new names, which what is typed
    /// in the input bar is painted by.
    fn redraw_after_output(&mut self, typed_stale: bool) {
        let now = self.now();
        self.access.mark_output(now);
        // Raw-mode state can change on any PTY output (vim enters alt
        // screen on launch, fzf flips termios, etc.). Re-check before
        // rendering the next frame.
        self.sync_raw_mode();

        // A command starting or finishing moves the cursor between
        // the input bar and the program: redraw the bars.
        let wanted = self
            .term
            .mux
            .focused_pane()
            .is_some_and(|pane| super::display::bar_cursor(pane, true).is_some());
        if wanted != self.view.bar_cursor_drawn || typed_stale {
            self.update_input_display();
        }

        // Selections are content-anchored (alacritty's model), so
        // new output does NOT invalidate them — alacritty rotates
        // the anchors with the scrollback and drops the selection
        // itself if the content scrolls out of history.
        self.update_display();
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
    ///
    /// With a surface in focus no pane is focused, and the shells of
    /// the tab are watched all the same: one whose program entered or
    /// left the alt screen is laid out again, its input bar gone or
    /// back. The flag follows the shell under the surface meanwhile,
    /// so the shell the focus goes to next is not taken to have
    /// changed screens, and its selection stays.
    pub(super) fn sync_raw_mode(&mut self) {
        let Some(terminal) = self.term.terminal() else {
            if self.surface_in_focus().is_some() {
                if let Some(shell) = self.term.shell_in_front() {
                    self.term.was_raw_mode = shell.terminal.is_alt_screen();
                }
                if self.term.chrome_dirty() {
                    self.update_input_display();
                }
            }
            return;
        };
        let raw = terminal.is_alt_screen();
        if raw == self.term.was_raw_mode {
            return;
        }
        self.term.was_raw_mode = raw;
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

/// What reading the PTYs turned up, for the window to act on once
/// every pane has been read.
#[derive(Default)]
struct PtyNews {
    exited_panes: Vec<u64>,
    /// The panes whose shell reported a new folder.
    moved: Vec<u64>,
    /// A shell reported a new folder: the saved layout is stale.
    folder_changed: bool,
    /// A shell said anew what it can run: what is typed may be
    /// painted differently now.
    names_changed: bool,
}

/// Feed what `pane`'s PTY has sent into its terminal, as read at
/// `now`. True when there was output.
fn read_output(pane: &mut crate::mux::Pane, news: &mut PtyNews, now: std::time::Instant) -> bool {
    let mut dirty = false;
    for event in pane.read_events() {
        match event {
            PtyEvent::Output(bytes) => {
                let folder = pane.terminal.cwd().map(std::path::Path::to_path_buf);
                pane.terminal.process_bytes(&bytes, now);
                if pane.terminal.cwd() != folder.as_deref() {
                    news.folder_changed = true;
                    news.moved.push(pane.id);
                }
                news.names_changed |= pane.terminal.take_shell_names_changed();
                pane.note_output(now);
                dirty = true;
            }
            PtyEvent::Exited => {
                news.exited_panes.push(pane.id);
            }
        }
    }
    dirty
}

/// A program set `pane`'s title, in output read at `now` (the same
/// `now` its command's start was stamped with, if that came in the
/// same batch). Every pane keeps its own; the tab and window show
/// the focused pane's.
fn take_title(pane: &mut crate::mux::Pane, title: String, now: std::time::Instant) {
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
                && now.saturating_duration_since(running.started) >= flux_mux::TITLE_SETTLE
                && !title.is_empty()
        })
        .map(|running| (title.clone(), running.started))
        .or_else(|| {
            // An earlier title of this command
            // stands until the program changes it.
            pane.command_title.take().filter(|_| !title.is_empty())
        });
    pane.title = (!title.is_empty()).then_some(title);
}
