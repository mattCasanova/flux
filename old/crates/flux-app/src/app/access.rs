//! The window as one text area to an accessibility client.
//!
//! A dictation app pastes with Cmd+V, then reads the focused element
//! through the macOS accessibility API to see that the text landed.
//! Through AccessKit the window holds one focused multi-line text
//! input, which macOS reports as an `AXTextArea`. At a prompt it holds
//! what is typed in the input box, the caret at the editor's cursor;
//! when a program has the keys it holds the text on the live screen
//! (where a key or a paste lands, whatever the user has scrolled to),
//! the caret where the next character goes. Flux answers and acts on
//! no request.
//!
//! What it does not do, as meant:
//! - A set-value from a client is allowed by macOS (the area is not
//!   read-only) and dropped by Flux, with a line in the log.
//! - `accessibilityFrameForRange` answers with the window's bounds:
//!   no node knows where on screen its text is drawn.
//! - Rows of history the painter pulls in above a short screen are
//!   not in the text.
//! - On macOS the adapter never deactivates and asks for the tree
//!   once, so the path that sends the whole text again when a client
//!   asks again (`Flags::asked`) runs only where the platform
//!   deactivates. It is kept for them.
//!
//! With `[accessibility] enabled = false` no adapter is made, and the
//! window is offered to no client. Read at launch only.
//!
//! Nothing is read until a client asks for the tree. From then on an
//! edit, a focus change or a tab switch has the text read at the next
//! turn of the event loop, and output at most once in [`OUTPUT_GAP`]
//! (`App::push_access`, from `run_timers`).

mod text;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Rect, TreeUpdate,
};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use super::{App, Terminals};
use text::{Text, tree};

/// While output floods, the screen's text is read at most once in
/// this long. The last of it is always read.
pub(crate) const OUTPUT_GAP: Duration = Duration::from_millis(100);

/// What the event loop and the accessibility handlers share. The
/// handlers may be called on another thread (on macOS they are not).
#[derive(Debug, Default)]
struct Flags {
    /// A client has asked for the tree: from now on it is kept current.
    active: AtomicBool,
    /// A client has asked for the tree since the text was last sent:
    /// it is sent whole at the next turn of the loop.
    asked: AtomicBool,
}

/// The window's accessibility adapter, and when the text it shows is
/// next read.
pub(crate) struct Access {
    /// `[accessibility] enabled` as Flux started: no adapter is made
    /// when it is off.
    enabled: bool,
    adapter: Option<accesskit_winit::Adapter>,
    flags: Arc<Flags>,
    /// An edit, a focus change or a tab switch: the text is read at
    /// the next turn of the loop.
    changed: bool,
    /// Output changed the screen: the text is read at this moment, so
    /// that a flood has it read at most once in [`OUTPUT_GAP`].
    output_due: Option<Instant>,
    /// When the text was last read.
    read_at: Option<Instant>,
    /// The text last sent: the same text is not sent twice.
    sent: Option<Text>,
    /// How many trees have been built and sent.
    trees: usize,
}

impl Access {
    /// Nothing sent yet, no adapter; one is made at `attach` only if
    /// `enabled`, which is `[accessibility] enabled` at launch.
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            adapter: None,
            flags: Arc::default(),
            changed: false,
            output_due: None,
            read_at: None,
            sent: None,
            trees: 0,
        }
    }

    /// Whether the window is to be offered to accessibility clients:
    /// if so it is made hidden, for `attach`.
    pub(crate) const fn enabled(&self) -> bool {
        self.enabled
    }

    /// Make the adapter for `window`, which must not have been shown:
    /// AccessKit panics on a window already on screen. `wake` wakes
    /// the event loop, so that the text goes out as soon as a client
    /// asks for it. Whether an adapter now has the window: not when
    /// accessibility is off, and then nothing is made.
    pub(crate) fn attach(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: &Window,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> bool {
        let Some(activation) = self.activation(wake) else {
            log::info!(
                "accessibility: off in the config ([accessibility] enabled = false); the window is offered to no client"
            );
            return false;
        };
        let deactivation = Deactivation {
            flags: Arc::clone(&self.flags),
        };
        self.adapter = Some(accesskit_winit::Adapter::with_direct_handlers(
            event_loop,
            window,
            activation,
            Requests,
            deactivation,
        ));
        true
    }

    /// What answers a client's first look at the window; none when
    /// accessibility is off, so that no adapter can be made.
    pub(crate) fn activation(&self, wake: Arc<dyn Fn() + Send + Sync>) -> Option<Activation> {
        self.enabled.then(|| Activation {
            flags: Arc::clone(&self.flags),
            wake,
        })
    }

    /// Hand a window event to the adapter, before Flux acts on it: it
    /// follows the window's focus from them.
    pub(crate) fn process_event(&mut self, window: &Window, event: &WindowEvent) {
        if let Some(adapter) = &mut self.adapter {
            adapter.process_event(window, event);
        }
    }

    /// An edit, a focus change or a tab switch: the text area may
    /// show something else. It is read at the next turn of the loop.
    pub(crate) const fn mark_changed(&mut self) {
        self.changed = true;
    }

    /// Output came at `now` in the tab in front. The text is read at
    /// once if it was last read [`OUTPUT_GAP`] ago or more, else when
    /// that much time has gone by. More output till then rides along.
    pub(crate) fn mark_output(&mut self, now: Instant) {
        if self.output_due.is_some() {
            return;
        }
        self.output_due = Some(match self.read_at {
            Some(read) => now.max(read + OUTPUT_GAP),
            None => now,
        });
    }

    /// Whether to read the text at `now`: a client listens, and it
    /// has changed, or output is due. Clears what it answers.
    fn due(&mut self, now: Instant) -> bool {
        if !self.flags.active.load(Ordering::Relaxed) {
            return false;
        }
        if self.flags.asked.swap(false, Ordering::Relaxed) {
            self.sent = None;
            self.changed = true;
        }
        let output = self.output_due.is_some_and(|at| now >= at);
        if !self.changed && !output {
            return false;
        }
        self.changed = false;
        self.output_due = None;
        self.read_at = Some(now);
        true
    }

    /// When output held back is to be read, for the loop to wake then.
    fn next_due(&self) -> Option<Instant> {
        if self.flags.active.load(Ordering::Relaxed) {
            self.output_due
        } else {
            None
        }
    }

    /// Send `text` to the client, unless it was the last sent.
    fn send(&mut self, text: Text, bounds: Rect) {
        if self.sent.as_ref() == Some(&text) {
            return;
        }
        log::debug!(
            "accessibility: text area sent: {} lines, {} characters, caret at line {} character {}",
            text.line_count(),
            text.characters(),
            text.caret().0,
            text.caret().1
        );
        let update = tree(&text, Some(bounds));
        self.trees += 1;
        // A test app has no window, and so no adapter.
        if let Some(adapter) = &mut self.adapter {
            adapter.update_if_active(|| update);
        }
        self.sent = Some(text);
    }
}

#[cfg(test)]
impl Access {
    /// The text a client reads now, whole; `None` before any is sent.
    pub(crate) fn value(&self) -> Option<String> {
        self.sent.as_ref().map(Text::value)
    }

    /// How many trees have been built and sent.
    pub(crate) const fn trees(&self) -> usize {
        self.trees
    }

    /// The caret a client reads now; `None` before any is sent.
    pub(crate) fn caret(&self) -> Option<(usize, usize)> {
        self.sent.as_ref().map(Text::caret)
    }
}

/// Answers a client's first look at the window.
pub(crate) struct Activation {
    flags: Arc<Flags>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl ActivationHandler for Activation {
    /// The event loop owns the app, so this cannot read the text: it
    /// answers with an empty text area and wakes the loop, which
    /// sends the real one in the same turn.
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        log::debug!("accessibility: a client asked for the window's tree");
        self.flags.active.store(true, Ordering::Relaxed);
        self.flags.asked.store(true, Ordering::Relaxed);
        (self.wake)();
        Some(tree(&Text::empty(), None))
    }
}

/// Takes a client's requests: focus, set the value, move the caret.
/// Flux acts on none of them; each is written to the log.
struct Requests;

impl ActionHandler for Requests {
    fn do_action(&mut self, request: ActionRequest) {
        log::debug!(
            "accessibility: a client asked for {:?} on node {:?} ({}); nothing done",
            request.action,
            request.target_node,
            if request.data.is_some() {
                "with data, not logged"
            } else {
                "no data"
            }
        );
    }
}

/// Hears that the client has gone (not on macOS, which never says).
struct Deactivation {
    flags: Arc<Flags>,
}

impl DeactivationHandler for Deactivation {
    fn deactivate_accessibility(&mut self) {
        log::debug!("accessibility: the client has gone; the text area is no longer sent");
        self.flags.active.store(false, Ordering::Relaxed);
    }
}

impl App {
    /// Read the text area and send it, if a client listens and it is
    /// due at `now`. When output held back is next due, for the loop
    /// to wake then.
    pub(super) fn push_access(&mut self, now: Instant) -> Option<Instant> {
        if !self.access.due(now) {
            return self.access.next_due();
        }
        let text = focused_text(&self.term);
        let screen = self.view.screen;
        let bounds = Rect::new(0.0, 0.0, f64::from(screen.width), f64::from(screen.height));
        self.access.send(text, bounds);
        None
    }
}

/// What the focused pane offers to type into: the input box at a
/// prompt, the screen when a program has the keys.
fn focused_text(term: &Terminals) -> Text {
    let Some(pane) = term.mux.focused_pane() else {
        log::debug!("accessibility: no pane has focus; the text area is empty");
        return Text::empty();
    };
    if term.pty_owns_keyboard() {
        Text::from_screen(pane.terminal.screen_text())
    } else {
        let input = &pane.input;
        Text::from_editor(
            input.buffer(),
            (input.cursor_line(), input.cursor_col_in_line()),
        )
    }
}
