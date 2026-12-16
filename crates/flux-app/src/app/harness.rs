//! Drives a whole `App` with no window: a headless renderer, fake
//! shells, and key and mouse input fed straight to the same entry
//! points `window_event` uses.
//!
//! This is where "what happens when I press X" is tested — routing
//! between the input box, the shell and overlays; the modal rules;
//! sidebar clicks; close confirmations.
//!
//! The renderer needs a GPU. Where there is none (a sandbox, a CI
//! runner without a driver) each test prints `SKIPPED` and passes;
//! `FLUX_REQUIRE_GPU=1` turns that into a failure, as for the
//! renderer's pixel tests.

use flux_types::num;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use flux_input::CommandHistory;
use flux_terminal::pty::{PtyEvent, WakeCallback};
use flux_terminal::{Domain, DomainId, Pty};

use super::{App, KeyInput, PopupState, Screen};
use crate::config::FluxConfig;
use crate::keys::{Action, KeySpec};

/// One fake shell: what was written to it, output waiting to be read
/// from it, and whether it claims to be in key-reading mode.
#[derive(Clone, Default)]
struct Shell {
    written: Arc<Mutex<Vec<u8>>>,
    pending: Arc<Mutex<Vec<PtyEvent>>>,
    raw: Arc<AtomicBool>,
    /// Every size the app told this shell to take.
    resizes: Arc<Mutex<Vec<(u16, u16)>>>,
    /// What it was asked to run, and where.
    spec: flux_terminal::SpawnSpec,
}

impl Pty for Shell {
    fn write(&mut self, data: &[u8]) -> Result<()> {
        self.written.lock().unwrap().extend_from_slice(data);
        Ok(())
    }
    fn read_events(&self) -> Vec<PtyEvent> {
        std::mem::take(&mut *self.pending.lock().unwrap())
    }
    fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        self.resizes.lock().unwrap().push((cols, rows));
        Ok(())
    }
    fn is_raw_mode(&self) -> bool {
        self.raw.load(Ordering::SeqCst)
    }
}

/// Which spawns the fake domain turns down.
#[derive(Clone, Default, PartialEq)]
enum Refuse {
    #[default]
    Nothing,
    /// A shell asked to start in this folder (one that exists but
    /// cannot be entered, say).
    Folder(std::path::PathBuf),
    Everything,
}

/// Hands out fake shells and remembers them in spawn order.
struct Shells {
    spawned: Arc<Mutex<Vec<Shell>>>,
    refuse: Arc<Mutex<Refuse>>,
}

impl Domain for Shells {
    fn spawn_pane(
        &self,
        spec: &flux_terminal::SpawnSpec,
        _cols: u16,
        _rows: u16,
        _wake: WakeCallback,
    ) -> Result<Box<dyn Pty + Send>> {
        // As the local domain does: a folder that is not there is
        // refused, not quietly swapped for another.
        if let Some(folder) = &spec.cwd
            && !folder.is_dir()
        {
            anyhow::bail!("cannot start in {}: not a folder", folder.display());
        }
        match &*self.refuse.lock().unwrap() {
            Refuse::Everything => anyhow::bail!("no shells today"),
            Refuse::Folder(folder) if spec.cwd.as_ref() == Some(folder) => {
                anyhow::bail!("cannot enter {}", folder.display())
            }
            _ => {}
        }
        let shell = Shell {
            spec: spec.clone(),
            ..Shell::default()
        };
        self.spawned.lock().unwrap().push(shell.clone());
        Ok(Box::new(shell))
    }
    fn id(&self) -> DomainId {
        0
    }
    fn name(&self) -> &'static str {
        "test"
    }
}

/// US keyboard: the character Shift turns `c` into, and back.
const US_SHIFT_PAIRS: &str = "1!2@3#4$5%6^7&8*9(0)-_=+[{]};:'\",<.>/?`~\\|";

fn us_shifted(c: char) -> char {
    let pairs: Vec<char> = US_SHIFT_PAIRS.chars().collect();
    pairs
        .chunks(2)
        .find(|pair| pair[0] == c)
        .map_or_else(|| c.to_ascii_uppercase(), |pair| pair[1])
}

fn us_unshifted(c: char) -> char {
    let pairs: Vec<char> = US_SHIFT_PAIRS.chars().collect();
    pairs
        .chunks(2)
        .find(|pair| pair[1] == c)
        .map_or_else(|| c.to_ascii_lowercase(), |pair| pair[0])
}

// OSC 133 markers, as Flux's shell integration sends them.
const PROMPT: &[u8] = b"\x1b]133;A\x1b\\$ \x1b]133;B\x1b\\";
const RUNNING: &[u8] = b"\x1b]133;C\x1b\\";

fn finished(code: i32) -> Vec<u8> {
    format!("\x1b]133;D;{code}\x1b\\").into_bytes()
}

struct TestApp {
    app: App,
    shells: Arc<Mutex<Vec<Shell>>>,
    /// Set to make the fake domain turn spawns down.
    refuse: Arc<Mutex<Refuse>>,
}

impl TestApp {
    /// An app with one tab at an integrated shell prompt, 1600x1000
    /// at 2x. `None` (after printing why) when no GPU is available.
    fn new() -> Option<Self> {
        let mut test = Self::bare()?;
        test.app.new_tab();
        assert_eq!(test.tabs(), 1, "first tab opened");
        test.feed(0, PROMPT);
        Some(test)
    }

    /// An app as it is at launch before any tab is opened.
    fn bare() -> Option<Self> {
        Self::bare_with(|_| {})
    }

    /// As [`Self::new`], in the theme called `name`.
    fn themed(name: &str) -> Option<Self> {
        let mut test = Self::bare_with(|config| config.theme.name = Some(name.into()))?;
        test.app.new_tab();
        test.feed(0, PROMPT);
        Some(test)
    }

    /// As [`Self::bare`], with the shipped config changed by `change`
    /// before the app is built from it.
    fn bare_with(change: impl FnOnce(&mut FluxConfig)) -> Option<Self> {
        let mut config = FluxConfig::from_str_for_test(include_str!(
            "../../../../resources/default-config.toml"
        ))
        .expect("the shipped default config parses");
        change(&mut config);
        let screen = Screen {
            width: 1600,
            height: 1000,
            scale: 2.0,
        };
        let font = flux_renderer::TerminalFont {
            family: "Menlo",
            size: config.font.size * screen.scale,
            line_height: config.font.line_height,
        };
        let style = flux_renderer::GlyphStyle::Regular;
        let made = flux_renderer::Renderer::new_headless(screen.width, screen.height, font, style);
        let mut renderer = match made {
            Ok(renderer) => renderer,
            Err(e) => {
                assert!(
                    std::env::var("FLUX_REQUIRE_GPU").as_deref() != Ok("1"),
                    "FLUX_REQUIRE_GPU is set but no headless renderer could be built: {e:#}"
                );
                eprintln!("SKIPPED: no headless renderer ({e:#})");
                return None;
            }
        };

        let mut app = App::new(config, Arc::new(|| {}), CommandHistory::in_memory(100));
        app.screen = screen;
        app.configure_renderer(&mut renderer);
        app.renderer = Some(renderer);

        let shells = Arc::new(Mutex::new(Vec::new()));
        let refuse = Arc::new(Mutex::new(Refuse::Nothing));
        app.mux.add_domain(Box::new(Shells {
            spawned: shells.clone(),
            refuse: refuse.clone(),
        }));
        Some(Self {
            app,
            shells,
            refuse,
        })
    }

    // ---- shells ----

    fn shell(&self, index: usize) -> Shell {
        self.shells.lock().unwrap()[index].clone()
    }

    /// Everything written to shell `index` so far, as text.
    fn written(&self, index: usize) -> String {
        String::from_utf8_lossy(&self.shell(index).written.lock().unwrap()).into_owned()
    }

    /// Shell `index` prints `bytes`; the app processes them.
    fn feed(&mut self, index: usize, bytes: &[u8]) {
        self.shell(index)
            .pending
            .lock()
            .unwrap()
            .push(PtyEvent::Output(bytes.to_vec()));
        self.app.process_pty_output();
    }

    /// Shell `index` exits; the app notices.
    fn exit(&mut self, index: usize) {
        self.shell(index)
            .pending
            .lock()
            .unwrap()
            .push(PtyEvent::Exited);
        self.app.process_pty_output();
    }

    // ---- keys ----

    /// A key press as winit reports it on a US keyboard: `logical` is
    /// what was typed with the modifiers applied; the unmodified key
    /// is the same physical key with none (`?` → `/`, `A` → `a`).
    fn press(&mut self, logical: Key, text: Option<&str>) {
        let unmodified = match &logical {
            Key::Character(s) => {
                let base: String = s.chars().map(us_unshifted).collect();
                Key::Character(base.as_str().into())
            }
            other => other.clone(),
        };
        self.app
            .handle_keyboard(&KeyInput::new(logical, unmodified, text));
    }

    fn key(&mut self, named: NamedKey) {
        // The text winit attaches to the named keys that have any.
        // macOS reports navigation and function keys as private-use
        // characters (NSUpArrowFunctionKey = U+F700, …).
        let text = match named {
            NamedKey::Enter => Some("\r"),
            NamedKey::Tab => Some("\t"),
            NamedKey::Escape => Some("\x1b"),
            NamedKey::Backspace => Some("\x7f"),
            NamedKey::ArrowUp => Some("\u{f700}"),
            NamedKey::ArrowDown => Some("\u{f701}"),
            NamedKey::ArrowLeft => Some("\u{f702}"),
            NamedKey::ArrowRight => Some("\u{f703}"),
            NamedKey::F5 => Some("\u{f708}"),
            NamedKey::Home => Some("\u{f729}"),
            NamedKey::End => Some("\u{f72b}"),
            NamedKey::PageUp => Some("\u{f72c}"),
            NamedKey::PageDown => Some("\u{f72d}"),
            NamedKey::Delete => Some("\u{f728}"),
            _ => None,
        };
        self.press(Key::Named(named), text);
    }

    /// Type printable text, one key press per character.
    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let s = c.to_string();
            self.press(Key::Character(s.as_str().into()), Some(&s));
        }
    }

    /// Press a key with modifiers held. `key` is the unshifted key;
    /// Shift is applied to it as a US keyboard would, and Ctrl turns
    /// a letter's text into its control byte, as winit reports it.
    fn chord(&mut self, mods: ModifiersState, key: Key) {
        // Each modifier going down is a key press of its own, with
        // no text, as a real keyboard sends it.
        let mut held = ModifiersState::empty();
        for (modifier, named) in [
            (ModifiersState::CONTROL, NamedKey::Control),
            (ModifiersState::ALT, NamedKey::Alt),
            (ModifiersState::SHIFT, NamedKey::Shift),
            (ModifiersState::SUPER, NamedKey::Super),
        ] {
            if mods.contains(modifier) {
                held |= modifier;
                self.app.modifiers = held;
                self.press(Key::Named(named), None);
            }
        }
        self.app.modifiers = mods;
        let (logical, text) = match key {
            Key::Character(s) => {
                let typed: String = if mods.shift_key() {
                    s.chars().map(us_shifted).collect()
                } else {
                    s.to_string()
                };
                let text = match typed.chars().next() {
                    Some(c) if mods.control_key() && c.is_ascii_alphabetic() => {
                        char::from(u8::try_from(c.to_ascii_lowercase()).unwrap() & 0x1f).to_string()
                    }
                    _ => typed.clone(),
                };
                (Key::Character(typed.as_str().into()), Some(text))
            }
            other => (other, None),
        };
        self.press(logical, text.as_deref());
        self.app.modifiers = ModifiersState::empty();
    }

    /// Press whatever chord is bound to `action` on this platform.
    fn act(&mut self, action: Action) {
        let chord = self
            .app
            .keymap
            .chord_for(action)
            .unwrap_or_else(|| panic!("{action:?} has no chord"))
            .clone();
        let mut mods = ModifiersState::empty();
        mods.set(ModifiersState::SUPER, chord.cmd);
        mods.set(ModifiersState::CONTROL, chord.ctrl);
        mods.set(ModifiersState::ALT, chord.alt);
        mods.set(ModifiersState::SHIFT, chord.shift);
        let logical = match chord.key {
            KeySpec::Char(c) => Key::Character(c.to_string().as_str().into()),
            KeySpec::Named(named) => Key::Named(named),
        };
        self.chord(mods, logical);
    }

    // ---- mouse ----

    fn move_to(&mut self, x: f64, y: f64) {
        self.app.on_cursor_moved(PhysicalPosition::new(x, y));
    }

    fn mouse_down(&mut self) {
        self.app
            .on_mouse_button(ElementState::Pressed, MouseButton::Left);
    }

    fn mouse_up(&mut self) {
        self.app
            .on_mouse_button(ElementState::Released, MouseButton::Left);
    }

    fn click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.mouse_down();
        self.mouse_up();
    }

    /// The middle of sidebar entry `index`.
    fn sidebar_entry(&self, index: usize) -> (f64, f64) {
        let renderer = self.app.renderer.as_ref().unwrap();
        let entry_h = f64::from(renderer.sidebar_entry_height());
        let top = f64::from(self.app.titlebar_height_px()) + f64::from(renderer.sidebar_top_pad());
        (
            f64::from(self.app.sidebar_width_px()) * 0.5,
            top + (num::f64_from_usize(index) + 0.5) * entry_h,
        )
    }

    /// The middle of sidebar entry `index`'s close button.
    fn sidebar_close(&self, index: usize) -> (f64, f64) {
        let rect = self.app.renderer.as_ref().unwrap().sidebar_close_rect(
            index,
            self.app.sidebar_width_px(),
            self.app.titlebar_height_px(),
        );
        (
            f64::from(rect.x + rect.width * 0.5),
            f64::from(rect.y + rect.height * 0.5),
        )
    }

    /// Somewhere in the middle of the focused pane's output.
    fn in_pane(&self) -> (f64, f64) {
        let viewport = self.app.mux.focused_pane().unwrap().viewport;
        (
            f64::from(viewport.x + viewport.width * 0.5),
            f64::from(viewport.y + viewport.height * 0.3),
        )
    }

    // ---- what to look at ----

    fn tabs(&self) -> usize {
        self.app.mux.tabs.len()
    }

    fn current_tab(&self) -> usize {
        self.app.mux.current_tab
    }

    fn panes(&self) -> usize {
        self.app.mux.focused_tab().unwrap().root.panes().len()
    }

    /// The focused pane's input box.
    fn input(&self) -> String {
        self.app.input_ref().unwrap().buffer().to_string()
    }

    fn cursor(&self) -> usize {
        self.app.input_ref().unwrap().cursor()
    }

    fn overlay(&self) -> bool {
        self.app.overlay_open()
    }
}

// ---- the prompt ----

#[test]
fn typing_at_the_prompt_fills_the_input_box_and_enter_sends_the_line() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("ls -la");
    assert_eq!(t.input(), "ls -la");
    assert_eq!(t.written(0), "", "nothing reaches the shell before Enter");

    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), "ls -la\r");
    assert_eq!(t.input(), "", "the box is cleared");
}

#[test]
fn an_empty_enter_at_an_integrated_prompt_sends_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), "");
}

#[test]
fn shift_enter_adds_a_line_and_the_whole_block_is_sent_as_one_paste() {
    let Some(mut t) = TestApp::new() else { return };
    // The shell asked for bracketed paste, as zsh does.
    t.feed(0, b"\x1b[?2004h");
    t.type_text("for x in 1 2");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.type_text("do echo $x; done");
    assert_eq!(t.input(), "for x in 1 2\ndo echo $x; done");

    t.key(NamedKey::Enter);
    assert_eq!(
        t.written(0),
        "\x1b[200~for x in 1 2\ndo echo $x; done\x1b[201~\r"
    );
}

#[test]
fn keys_go_straight_to_a_running_program() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("cat");
    t.key(NamedKey::Enter);
    t.feed(0, RUNNING);

    t.type_text("hi");
    t.key(NamedKey::Enter);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.written(0), "cat\rhi\r\x1b[A");
    assert_eq!(t.input(), "", "the input box stays out of it");

    // Ctrl+C reaches it as the control byte.
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert!(t.written(0).ends_with('\x03'));

    // Back at a prompt, typing is the input box's again.
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.type_text("x");
    assert_eq!(t.input(), "x");
}

#[test]
fn unbound_super_chords_type_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.chord(ModifiersState::SUPER, Key::Character("j".into()));
    assert_eq!((t.input().as_str(), t.written(0).as_str()), ("", ""));

    t.feed(0, RUNNING);
    t.chord(ModifiersState::SUPER, Key::Character("j".into()));
    assert_eq!(t.written(0), "", "nor into a running program");
}

// ---- tabs and panes ----

#[test]
fn tab_and_pane_actions_do_what_they_say() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    assert_eq!((t.tabs(), t.current_tab()), (2, 1));
    t.act(Action::Tab1);
    assert_eq!(t.current_tab(), 0);
    t.act(Action::NextTab);
    assert_eq!(t.current_tab(), 1);
    t.act(Action::PrevTab);
    assert_eq!(t.current_tab(), 0);

    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 2);
    let right = t.app.mux.focused_pane().unwrap().id;
    t.act(Action::FocusPaneLeft);
    let left = t.app.mux.focused_pane().unwrap().id;
    assert_ne!(left, right, "focus moved to the other pane");

    // Each pane has its own input box.
    t.type_text("left");
    t.act(Action::FocusPaneRight);
    assert_eq!(t.input(), "");
    t.act(Action::FocusPaneLeft);
    assert_eq!(t.input(), "left");

    t.act(Action::ClosePane);
    assert_eq!((t.panes(), t.tabs()), (1, 2));
    t.act(Action::CloseTab);
    assert_eq!(t.tabs(), 1);
    assert!(!t.app.shell_exited);
}

#[test]
fn closing_the_last_tab_ends_the_app() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::ClosePane);
    assert!(t.app.shell_exited, "the lone pane was the lone tab");
}

/// With one pane the leader+arrow chords have nowhere to go, so they
/// fall through and move the cursor; with a split they move focus.
#[test]
fn pane_focus_arrows_move_the_cursor_when_there_is_one_pane() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("abc");
    assert_eq!(t.cursor(), 3);
    t.act(Action::FocusPaneLeft);
    assert_eq!(t.cursor(), 2, "fell through to the input box");

    t.act(Action::SplitRight);
    t.type_text("xy");
    let before = t.app.mux.focused_pane().unwrap().id;
    t.act(Action::FocusPaneLeft);
    assert_ne!(t.app.mux.focused_pane().unwrap().id, before);
    t.act(Action::FocusPaneRight);
    assert_eq!(t.cursor(), 2, "the cursor in the split pane did not move");
}

/// A tab's only pane with a command running: the first press warns,
/// the second closes. (Pane and tab confirmations used to cancel each
/// other, so this could never close.)
#[test]
fn a_lone_busy_pane_closes_on_the_second_press() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);

    t.act(Action::ClosePane);
    assert_eq!(t.tabs(), 2, "first press only warns");
    assert!(t.app.notices.asked_about().is_some());
    t.act(Action::ClosePane);
    assert_eq!(t.tabs(), 1, "second press closes");
}

#[test]
fn text_size_keys_refit_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    let cols = |t: &TestApp| t.app.mux.focused_pane().unwrap().terminal.cols();
    let normal = cols(&t);
    t.act(Action::FontBigger);
    t.act(Action::FontBigger);
    assert!(cols(&t) < normal, "bigger text, fewer columns");
    t.act(Action::FontReset);
    assert_eq!(cols(&t), normal);
    t.act(Action::FontSmaller);
    assert!(cols(&t) > normal);
}

// ---- overlays are modal ----

#[test]
fn the_cheat_sheet_takes_every_key_until_it_is_closed() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::ShowShortcuts);
    assert!(t.overlay());

    t.type_text("rm -rf");
    t.key(NamedKey::Enter);
    t.act(Action::NewTab);
    t.act(Action::SplitRight);
    assert_eq!(t.input(), "", "nothing typed into the input box");
    assert_eq!(t.written(0), "", "nothing sent to the shell");
    assert_eq!((t.tabs(), t.panes()), (1, 1), "no shortcut ran behind it");
    assert!(t.overlay(), "still open");

    t.key(NamedKey::Escape);
    assert!(!t.overlay());
    t.type_text("ok");
    assert_eq!(t.input(), "ok");
}

#[test]
fn the_same_chord_closes_an_overlay_and_the_other_switches() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::ShowShortcuts);
    t.act(Action::ShowShortcuts);
    assert!(!t.overlay(), "pressed again: closed");

    t.act(Action::ShowShortcuts);
    t.act(Action::CommandPalette);
    assert!(matches!(t.app.popup, PopupState::Palette), "switched");
    t.act(Action::CommandPalette);
    assert!(!t.overlay());
}

#[test]
fn the_palette_runs_the_picked_action_and_closes() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("new tab");
    assert_eq!(t.app.palette.query, "new tab");
    assert_eq!(t.input(), "", "the query is not the input box");

    t.key(NamedKey::Enter);
    assert!(!t.overlay());
    assert_eq!(t.tabs(), 2);
}

#[test]
fn the_palette_steps_backspaces_and_survives_no_match() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("split");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.app.palette.picked(), Some(Action::SplitRight));
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.app.palette.picked(), Some(Action::SplitDown));

    t.type_text("zzz");
    t.key(NamedKey::Enter);
    assert!(!t.overlay(), "Enter with no match just closes");
    assert_eq!(t.panes(), 1);

    t.act(Action::CommandPalette);
    assert_eq!(t.app.palette.query, "", "reopens empty");
    t.type_text("ab");
    t.key(NamedKey::Backspace);
    assert_eq!(t.app.palette.query, "a");
}

/// Inside a full-screen program the input box is not in play, so the
/// palette must not offer what only works at the prompt.
#[test]
fn the_palette_hides_prompt_only_actions_while_a_program_runs() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.act(Action::CommandPalette);
    t.type_text("undo");
    assert_eq!(t.app.palette.picked(), None);
    t.key(NamedKey::Escape);

    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.act(Action::CommandPalette);
    t.type_text("undo");
    assert_eq!(t.app.palette.picked(), Some(Action::Undo));
}

#[test]
fn opening_an_overlay_closes_the_search_bar() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::Find);
    assert!(matches!(t.app.popup, PopupState::Search));
    t.type_text("needle");
    assert_eq!(t.app.search.query, "needle");
    assert_eq!(t.input(), "", "search text is not the input box");

    t.act(Action::ShowShortcuts);
    assert!(matches!(t.app.popup, PopupState::Shortcuts));
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.popup, PopupState::Hidden));
}

// ---- the mouse ----

#[test]
fn clicking_a_sidebar_tab_switches_to_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    assert_eq!(t.current_tab(), 2);

    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert_eq!(t.current_tab(), 0);
    assert_eq!(t.app.sidebar_hover, Some(0));
    assert!(!t.app.mouse.swallow_release, "the release was consumed");
}

/// The press that closes an overlay is consumed; so is its release.
/// A full-screen program that asked for mouse events (vim with
/// `mouse=a`, Claude Code) would otherwise receive a button release
/// it never saw pressed.
#[test]
fn the_click_that_closes_an_overlay_sends_the_program_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    // Alt screen + mouse reporting in SGR encoding.
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1006h");
    assert!(t.app.raw_mode());
    let (x, y) = t.in_pane();

    // A plain click is forwarded: press and release.
    t.click(x, y);
    let forwarded = t.written(0);
    assert!(forwarded.contains("\x1b[<0;"), "{forwarded:?}");
    assert!(
        forwarded.ends_with('m'),
        "release is the lower-case m: {forwarded:?}"
    );

    // With an overlay up, the same click closes it and sends nothing
    // — neither the press nor the release.
    t.act(Action::ShowShortcuts);
    assert!(t.overlay());
    t.click(x, y);
    assert!(!t.overlay());
    assert_eq!(t.written(0), forwarded, "something leaked to the program");

    // The next click is forwarded again.
    t.click(x, y);
    assert_eq!(t.written(0).len(), forwarded.len() * 2);
}

#[test]
fn a_click_anywhere_closes_an_overlay_and_does_nothing_else() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    assert_eq!(t.current_tab(), 1);
    t.act(Action::CommandPalette);

    // Right on tab 0 in the sidebar: it must not switch.
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(!t.overlay(), "the click closed the palette");
    assert_eq!(t.current_tab(), 1, "and did not reach the sidebar");

    // The next click is an ordinary one.
    t.click(x, y);
    assert_eq!(t.current_tab(), 0);
}

#[test]
fn the_wheel_moves_the_palette_pick_not_the_terminal() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let first = t.app.palette.picked();
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -2.0));
    assert_eq!(t.app.palette.selected, 2);
    assert_ne!(t.app.palette.picked(), first);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 5.0));
    assert_eq!(t.app.palette.selected, 0, "clamped at the top");
}

#[test]
fn the_sidebar_close_button_closes_that_tab_without_showing_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    assert_eq!((t.tabs(), t.current_tab()), (3, 2));

    // Hover tab 0, then click its close button.
    let (x, y) = t.sidebar_close(0);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar_hover, Some(0));
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 2);
    assert_eq!(
        t.current_tab(),
        1,
        "still on the same tab (it moved up a slot)"
    );
    // The pointer has not moved: the tab now under it is hovered, so
    // a second click closes that one too.
    assert_eq!(t.app.sidebar_hover, Some(0));
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 1);
}

/// The confirmation belongs to one tab. Armed for a busy tab, it must
/// not be spent on a different busy tab that slid into its slot.
#[test]
fn a_close_confirmation_cannot_be_spent_on_another_tab() {
    let Some(mut t) = TestApp::new() else { return };
    for shell in 1..=3 {
        t.act(Action::NewTab);
        t.feed(shell, PROMPT);
    }
    // Tabs: 0 idle (on screen after the click below), 1 idle, 2 and 3 busy.
    t.feed(2, RUNNING);
    t.feed(3, RUNNING);
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);

    let (cx, cy) = t.sidebar_close(2);
    t.click(cx, cy);
    assert_eq!(t.tabs(), 4, "busy tab: first click only warns");
    assert!(t.app.notices.asked_about().is_some());

    // Tab 1's shell exits by itself; the other busy tab slides into
    // slot 2, under the armed confirmation's old position.
    t.exit(1);
    assert_eq!(t.tabs(), 3);
    assert!(
        t.app.notices.asked_about().is_some(),
        "still armed, for the old tab"
    );

    t.move_to(cx, cy);
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 3, "a different tab: it gets its own warning");
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 2, "and closes on its own second click");
}

/// Closing anything spends an armed confirmation.
#[test]
fn closing_another_tab_disarms_a_pending_confirmation() {
    let Some(mut t) = TestApp::new() else { return };
    for shell in 1..=2 {
        t.act(Action::NewTab);
        t.feed(shell, PROMPT);
    }
    t.feed(2, RUNNING);
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);

    let (cx, cy) = t.sidebar_close(2);
    t.click(cx, cy);
    assert!(t.app.notices.asked_about().is_some());
    let (bx, by) = t.sidebar_close(1);
    t.click(bx, by);
    assert_eq!(t.tabs(), 2);
    assert!(t.app.notices.asked_about().is_none());
}

#[test]
fn the_pointer_leaving_the_window_clears_the_hover() {
    let Some(mut t) = TestApp::new() else { return };
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar_hover, Some(0));
    t.app.on_cursor_left();
    assert_eq!(t.app.sidebar_hover, None);
    // Closing an overlay must not re-hover from the stale position.
    t.act(Action::ShowShortcuts);
    t.key(NamedKey::Escape);
    assert_eq!(t.app.sidebar_hover, None);
}

#[test]
fn clicking_a_pane_focuses_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitRight);
    let right = t.app.mux.focused_pane().unwrap().id;
    t.act(Action::FocusPaneLeft);
    let left = t.app.mux.focused_pane().unwrap().id;
    assert_ne!(left, right);

    // The right pane is the second half of the content area.
    let (x, y) = t.in_pane();
    let right_x = x + f64::from(t.app.mux.focused_pane().unwrap().viewport.width);
    t.click(right_x, y);
    assert_eq!(t.app.mux.focused_pane().unwrap().id, right);
}

// ---- the sidebar's picture ----

#[test]
fn a_background_tab_is_flagged_when_its_command_fails_and_cleared_when_shown() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.act(Action::Tab1);

    t.feed(1, RUNNING);
    t.feed(1, &finished(2));
    assert_eq!(
        t.app.mux.tabs[1].attention,
        Some(crate::mux::Attention::Failed)
    );
    t.act(Action::Tab2);
    assert_eq!(t.app.mux.tabs[1].attention, None);
}

// ---- window changes ----

/// Moving to a display with another scale sends the new scale and
/// then the new size. Each shell must be resized once, to the final
/// grid — not once against the old size and again against the new.
#[test]
fn a_scale_change_resizes_each_shell_once() {
    let Some(mut t) = TestApp::new() else { return };
    let before = t.shell(0).resizes.lock().unwrap().len();
    let grid = |t: &TestApp| {
        let terminal = &t.app.mux.focused_pane().unwrap().terminal;
        (terminal.cols(), terminal.rows())
    };
    let at_2x = grid(&t);

    // 1600x1000 @2x → the same window on a 1x display: 800x500.
    t.app.on_scale_changed(1.0, (800, 500));
    t.app.handle_resize(800, 500);
    let resizes = t.shell(0).resizes.lock().unwrap()[before..].to_vec();
    assert!(resizes.len() <= 1, "resized more than once: {resizes:?}");
    // Same logical size, same font in points: about the same grid.
    let at_1x = grid(&t);
    assert!(at_1x.0.abs_diff(at_2x.0) <= 1 && at_1x.1.abs_diff(at_2x.1) <= 1);
}

#[test]
fn resizing_the_window_refits_the_grid_and_tells_the_shell() {
    let Some(mut t) = TestApp::new() else { return };
    let cols = t.app.mux.focused_pane().unwrap().terminal.cols();
    t.app.handle_resize(1200, 1000);
    let narrower = t.app.mux.focused_pane().unwrap().terminal.cols();
    assert!(narrower < cols);
    let last = *t.shell(0).resizes.lock().unwrap().last().unwrap();
    assert_eq!(usize::from(last.0), narrower);
}

// ---- the input box ----

#[test]
fn undo_and_redo_work_on_the_input_box() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("echo one");
    t.act(Action::Undo);
    assert_eq!(t.input(), "echo ", "typing is undone a word at a time");
    t.act(Action::Redo);
    assert_eq!(t.input(), "echo one");
    assert_eq!(t.written(0), "");
}

#[test]
fn arrows_recall_history_and_move_within_a_multi_line_edit() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["first", "second"] {
        t.type_text(command);
        t.key(NamedKey::Enter);
    }
    // Up walks back through what was run; Down comes forward again.
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "second");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "first");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "second");
    // Escape abandons the recall.
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "");
    assert_eq!(
        t.written(0),
        "first\rsecond\r",
        "that Escape was not sent on"
    );

    // In a two-line edit, Up from the second line moves the cursor;
    // only from the first line does it reach for history.
    t.type_text("one");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.type_text("two");
    let end = t.cursor();
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "one\ntwo", "still the same edit");
    assert!(t.cursor() < end, "the cursor moved up a line");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.cursor(), end);
}

#[test]
fn editing_keys_edit_the_input_box() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("abcd");
    t.key(NamedKey::Backspace);
    assert_eq!(t.input(), "abc");
    t.key(NamedKey::Home);
    assert_eq!(t.cursor(), 0);
    t.key(NamedKey::Delete);
    assert_eq!(t.input(), "bc");
    t.key(NamedKey::End);
    assert_eq!(t.cursor(), 2);
    t.key(NamedKey::ArrowLeft);
    t.type_text("X");
    assert_eq!(t.input(), "bXc");
    t.key(NamedKey::ArrowRight);
    assert_eq!(t.cursor(), 3);
    assert_eq!(t.written(0), "", "none of it reached the shell");
}

/// Ctrl+C at the prompt clears what was typed and still reaches the
/// shell (which redraws its prompt).
#[test]
fn ctrl_c_at_the_prompt_clears_the_input_box() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("half a command");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    assert_eq!(t.written(0), "\x03");
}

/// What Escape does at the prompt today: it leaves the typed text
/// alone, and with nothing to dismiss the ESC byte goes to the shell.
/// (Pinned as found — whether Escape should clear the input box
/// instead is an open question, not a decision made here.)
#[test]
fn escape_at_the_prompt_leaves_the_text_and_reaches_the_shell() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("oops");
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "oops");
    assert_eq!(t.written(0), "\x1b");
}

/// Tab completes a path against the shell's working directory: one
/// match completes inline, several open a menu that Tab cycles and
/// Enter fills in — without running the command.
#[test]
fn tab_completes_paths_and_enter_picks_from_the_menu_without_submitting() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-{}", std::process::id()));
    for name in ["alpha", "albatross", "beta"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    // The shell reports its directory (OSC 7).
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );

    one_match_is_completed_in_place(&mut t);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    enter_fills_in_the_pick_from_the_menu_and_runs_nothing(&mut t);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    escape_closes_the_menu_and_leaves_the_text_alone(&mut t);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One match: completed in place, no menu.
fn one_match_is_completed_in_place(t: &mut TestApp) {
    t.type_text("cd b");
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), "cd beta/");
    assert!(matches!(t.app.popup, PopupState::Hidden));
}

/// Two matches: a menu. Enter fills in the pick and does not run it.
fn enter_fills_in_the_pick_from_the_menu_and_runs_nothing(t: &mut TestApp) {
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.popup, PopupState::Autocomplete));
    t.key(NamedKey::Tab);
    t.key(NamedKey::Enter);
    assert!(matches!(t.app.popup, PopupState::Hidden));
    let filled = t.input();
    assert!(
        filled == "cd alpha/" || filled == "cd albatross/",
        "{filled:?}"
    );
    assert!(
        !t.written(0).contains('\r'),
        "picking from the menu ran nothing"
    );
}

/// Escape closes a menu and leaves the text alone.
fn escape_closes_the_menu_and_leaves_the_text_alone(t: &mut TestApp) {
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.popup, PopupState::Autocomplete));
    let before = t.written(0);
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.popup, PopupState::Hidden));
    assert_eq!(t.input(), "cd al");
    assert_eq!(t.written(0), before, "that Escape was the menu's");
}

// ---- scrollback ----

/// Fill shell `index` with enough output to scroll.
fn fill_scrollback(t: &mut TestApp, index: usize) {
    let mut out = RUNNING.to_vec();
    for line in 0..200 {
        out.extend_from_slice(format!("line {line}\r\n").as_bytes());
    }
    out.extend_from_slice(&finished(0));
    out.extend_from_slice(PROMPT);
    t.feed(index, &out);
}

fn offset(t: &TestApp) -> usize {
    t.app.terminal().unwrap().display_offset()
}

#[test]
fn scroll_keys_and_the_wheel_move_through_scrollback_and_typing_returns() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    assert_eq!(offset(&t), 0);

    t.act(Action::ScrollPageUp);
    let page = offset(&t);
    assert!(page > 0);
    t.act(Action::ScrollLineUp);
    assert_eq!(offset(&t), page + 1);
    t.act(Action::ScrollPageDown);
    t.act(Action::ScrollLineDown);
    assert_eq!(offset(&t), 0);

    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 3.0));
    assert_eq!(offset(&t), 3, "wheel up goes back in history");

    // Submitting a command snaps back to the live tail.
    t.type_text("ls");
    t.key(NamedKey::Enter);
    assert_eq!(offset(&t), 0);
}

/// With an overlay open the wheel belongs to the overlay: the
/// terminal behind it must not scroll.
#[test]
fn the_wheel_does_not_scroll_the_terminal_behind_an_overlay() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    for action in [Action::ShowShortcuts, Action::CommandPalette] {
        t.act(action);
        t.app
            .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 5.0));
        assert_eq!(offset(&t), 0, "{action:?}");
        t.key(NamedKey::Escape);
    }
}

#[test]
fn search_steps_through_matches_and_escape_closes_it() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    t.act(Action::Find);
    t.type_text("line 1");
    let (first, total) = t.app.terminal().unwrap().search_status().unwrap();
    assert!(total > 10, "line 1, line 10..19, line 100..199");
    let first = first.expect("a match is focused");

    t.key(NamedKey::Enter);
    let (next, _) = t.app.terminal().unwrap().search_status().unwrap();
    assert_ne!(next, Some(first), "Enter moved to another match");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    let (back, _) = t.app.terminal().unwrap().search_status().unwrap();
    assert_eq!(back, Some(first), "Shift+Enter went back");

    assert_eq!(t.input(), "", "none of it reached the input box");
    assert_eq!(t.written(0), "");
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.popup, PopupState::Hidden));
    assert!(!t.app.terminal().unwrap().search_active());
}

/// macOS reports arrows and F-keys as private-use characters. They
/// are key codes: they must never be typed into the search bar, the
/// palette or the input box.
#[test]
fn navigation_and_function_keys_are_never_typed_as_text() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("ab");
    for key in [NamedKey::F5, NamedKey::ArrowLeft, NamedKey::ArrowRight] {
        t.key(key);
    }
    assert_eq!(t.input(), "ab");

    t.act(Action::Find);
    t.type_text("x");
    for key in [
        NamedKey::ArrowLeft,
        NamedKey::ArrowRight,
        NamedKey::F5,
        NamedKey::Home,
        NamedKey::PageDown,
    ] {
        t.key(key);
    }
    assert_eq!(t.app.search.query, "x");
    t.key(NamedKey::Escape);

    t.act(Action::CommandPalette);
    t.type_text("y");
    for key in [NamedKey::ArrowLeft, NamedKey::F5, NamedKey::Home] {
        t.key(key);
    }
    assert_eq!(t.app.palette.query, "y");
}

#[test]
fn block_keys_select_blocks_and_escape_clears_the_selection() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    assert!(!t.app.terminal().unwrap().has_block_selection());
    t.act(Action::PrevBlock);
    assert!(t.app.terminal().unwrap().has_block_selection());
    t.key(NamedKey::Escape);
    assert!(!t.app.terminal().unwrap().has_block_selection());
}

/// With a block selected, plain Up and Down move from block to
/// block and leave the command history alone. Down from the newest
/// block, or typing, gives the arrows back to the input box.
#[test]
fn arrows_move_the_block_selection_while_a_block_is_selected() {
    let Some(mut t) = TestApp::new() else { return };
    for name in ["one", "two", "three"] {
        t.type_text(&format!("echo {name}"));
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, format!("{name}\r\n").as_bytes());
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }

    the_arrows_walk_the_blocks_and_leave_the_history_alone(&mut t);
    down_from_the_newest_block_gives_the_arrows_back(&mut t);
    typing_lets_go_of_the_block(&mut t);
    with_text_in_the_box_the_arrows_are_the_boxs(&mut t);
    running_a_command_lets_go_of_the_block(&mut t);
}

/// The text of the block picked out, if one is.
fn selected_block(t: &TestApp) -> Option<String> {
    t.app.terminal().unwrap().selected_block_text()
}

/// Whether a block is picked out and holds `word`.
fn selected_block_has(t: &TestApp, word: &str) -> bool {
    selected_block(t).is_some_and(|text| text.contains(word))
}

/// With a block picked out and the box empty, Up and Down move from
/// block to block, stop at the oldest, and recall nothing.
fn the_arrows_walk_the_blocks_and_leave_the_history_alone(t: &mut TestApp) {
    t.act(Action::PrevBlock);
    assert!(selected_block_has(t, "three"), "{:?}", selected_block(t));
    t.key(NamedKey::ArrowUp);
    assert!(selected_block_has(t, "two"), "{:?}", selected_block(t));
    assert_eq!(t.input(), "", "the history was not walked");
    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::ArrowUp);
    assert!(selected_block_has(t, "one"), "stops at the oldest");
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    assert!(selected_block_has(t, "three"));
}

/// Down from the newest: back to the input box.
fn down_from_the_newest_block_gives_the_arrows_back(t: &mut TestApp) {
    t.key(NamedKey::ArrowDown);
    assert_eq!(selected_block(t), None);
    assert_eq!(t.input(), "");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo three", "the arrows are history's again");
    t.key(NamedKey::Escape);
}

/// Typing lets go of the block too.
fn typing_lets_go_of_the_block(t: &mut TestApp) {
    t.act(Action::PrevBlock);
    t.type_text("l");
    assert_eq!(selected_block(t), None);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo three");
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
}

/// With text in the box the arrows are the box's, block picked out
/// or not: here they move between the lines of a draft.
fn with_text_in_the_box_the_arrows_are_the_boxs(t: &mut TestApp) {
    t.type_text("a");
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.type_text("b");
    t.act(Action::PrevBlock);
    assert!(selected_block_has(t, "three"));
    t.key(NamedKey::ArrowUp);
    assert!(selected_block_has(t, "three"), "the block did not move");
    assert_eq!(t.app.input_ref().unwrap().cursor_line(), 0);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
}

/// Running a command lets go of the block: Up is then history.
fn running_a_command_lets_go_of_the_block(t: &mut TestApp) {
    t.act(Action::PrevBlock);
    assert!(selected_block(t).is_some());
    t.key(NamedKey::Enter);
    assert_eq!(selected_block(t), None);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo three");
}

// ---- full-screen programs ----

/// In a full-screen program with no mouse reporting the wheel becomes
/// arrow keys (what `less` and `man` expect); with reporting on it is
/// forwarded as wheel events.
#[test]
fn the_wheel_in_a_full_screen_program_becomes_arrows_or_is_forwarded() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1007h");
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 2.0));
    assert_eq!(t.written(0), "\x1b[A\x1b[A");

    t.feed(0, b"\x1b[?1000h\x1b[?1006h");
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -1.0));
    let sent = t.written(0);
    assert!(
        sent.contains("\x1b[<65;"),
        "wheel down as SGR button 65: {sent:?}"
    );
}

/// A drag in a mouse-reporting program is forwarded press, motion,
/// release — and ends cleanly.
#[test]
fn a_drag_in_a_mouse_reporting_program_is_forwarded_and_ends() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1002h\x1b[?1006h");
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(x + 200.0, y + 100.0);
    t.mouse_up();
    let sent = t.written(0);
    assert!(sent.starts_with("\x1b[<0;"), "press: {sent:?}");
    assert!(sent.contains("\x1b[<32;"), "drag motion: {sent:?}");
    assert!(sent.ends_with('m'), "release: {sent:?}");

    // Nothing more is sent for plain motion afterwards.
    let len = sent.len();
    t.move_to(x + 300.0, y);
    assert_eq!(t.written(0).len(), len);
}

// ---- selection ----

#[test]
fn dragging_over_output_selects_text() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let viewport = t.app.mux.focused_pane().unwrap().viewport;
    let (x, y) = (
        f64::from(viewport.x) + 4.0,
        f64::from(viewport.y + viewport.height * 0.5),
    );
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(x + 300.0, y);
    t.mouse_up();
    let terminal = t.app.terminal().unwrap();
    assert!(terminal.has_selection());
    let text = terminal.selection_text().unwrap();
    assert!(text.starts_with("line "), "{text:?}");
}

// ---- zoom ----

/// Two panes side by side, focus on the right one (shell 1).
fn split_app() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 2);
    Some(t)
}

impl TestApp {
    fn zoomed(&self) -> bool {
        self.app.mux.focused_tab().unwrap().is_zoomed()
    }

    fn shown(&self) -> usize {
        self.app.mux.focused_tab().unwrap().visible_panes().len()
    }

    fn resize_count(&self, shell: usize) -> usize {
        self.shell(shell).resizes.lock().unwrap().len()
    }

    fn focus_width(&self) -> f32 {
        self.app.mux.focused_pane().unwrap().viewport.width
    }

    /// True when a notice is drawn. Also checks that what is drawn
    /// is what the app says belongs on screen: a missed refresh
    /// leaves the two apart.
    fn notice(&self) -> bool {
        let drawn = self.app.renderer.as_ref().unwrap().notice();
        assert_eq!(
            drawn,
            self.app.notice_text(std::time::Instant::now()).as_deref()
        );
        drawn.is_some()
    }

    fn notice_text(&self) -> String {
        assert!(self.notice());
        self.app
            .renderer
            .as_ref()
            .unwrap()
            .notice()
            .unwrap()
            .to_string()
    }
}

#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn zoom_shows_the_focused_pane_alone_and_restores_it() {
    let Some(mut t) = split_app() else { return };
    let half = t.focus_width();
    let split_size = *t.shell(1).resizes.lock().unwrap().last().unwrap();
    let hidden_resizes = t.resize_count(0);

    t.act(Action::ZoomPane);
    assert!(t.zoomed());
    assert_eq!((t.shown(), t.panes()), (1, 2), "hidden, not closed");
    assert!(t.focus_width() > half * 1.9, "the pane takes the whole tab");
    let zoomed_size = *t.shell(1).resizes.lock().unwrap().last().unwrap();
    assert!(
        zoomed_size.0 > split_size.0,
        "its shell is told the new width"
    );
    assert!(t.notice(), "a notice says panes are hidden");

    t.act(Action::ZoomPane);
    assert!(!t.zoomed());
    assert_eq!(t.shown(), 2);
    assert_eq!(t.focus_width(), half);
    assert_eq!(
        *t.shell(1).resizes.lock().unwrap().last().unwrap(),
        split_size
    );
    assert!(!t.notice());
    assert_eq!(
        t.resize_count(0),
        hidden_resizes,
        "the hidden pane's shell was never resized"
    );
}

#[test]
fn zoom_does_nothing_in_a_tab_with_one_pane() {
    let Some(mut t) = TestApp::new() else { return };
    let resizes = t.resize_count(0);
    t.act(Action::ZoomPane);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!(t.resize_count(0), resizes);
}

#[test]
fn a_hidden_pane_keeps_running_and_cannot_be_clicked() {
    let Some(mut t) = split_app() else { return };
    let right = t.app.mux.focused_pane().unwrap().id;
    let (x, y) = t.in_pane();
    let left_x = x - f64::from(t.focus_width());
    t.act(Action::ZoomPane);

    // Where the left pane used to be now belongs to the zoomed one.
    t.click(left_x, y);
    assert_eq!(t.app.mux.focused_pane().unwrap().id, right);
    assert!(t.zoomed());

    // Its shell still prints, and the text is there on return.
    t.feed(0, b"still here\r\n");
    t.act(Action::ZoomPane);
    t.act(Action::FocusPaneLeft);
    let left = t.app.mux.focused_pane_mut().unwrap();
    let grid = left.terminal.grid_snapshot();
    let text: String = grid.cells.iter().map(|c| c.character).collect();
    assert!(text.contains("still here"), "hidden pane's output was kept");
}

#[test]
fn moving_focus_leaves_zoom_and_moves() {
    let Some(mut t) = split_app() else { return };
    let right = t.app.mux.focused_pane().unwrap().id;
    t.act(Action::ZoomPane);
    t.act(Action::FocusPaneLeft);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!(t.shown(), 2);
    assert_ne!(t.app.mux.focused_pane().unwrap().id, right, "focus moved");
}

#[test]
fn splitting_leaves_zoom_so_the_new_pane_is_seen() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.act(Action::SplitDown);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (3, 3));
}

#[test]
fn closing_the_zoomed_pane_brings_the_others_back() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::SplitDown);
    t.act(Action::ZoomPane);
    t.act(Action::ClosePane);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (2, 2));
}

#[test]
fn zoom_ends_when_the_zoomed_shell_exits_or_the_last_hidden_one_does() {
    // The zoomed pane's own shell exits.
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.exit(1);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (1, 1));

    // The only hidden pane's shell exits: nothing is hidden any more.
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.exit(0);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!((t.shown(), t.panes()), (1, 1));

    // One of two hidden panes exits: still zoomed over the other.
    let Some(mut t) = split_app() else { return };
    t.act(Action::SplitDown);
    t.act(Action::ZoomPane);
    t.exit(0);
    assert!(t.zoomed() && t.notice());
    assert_eq!((t.shown(), t.panes()), (1, 2));
}

#[test]
fn zoom_belongs_to_its_tab() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    t.act(Action::NewTab);
    assert!(!t.zoomed() && !t.notice(), "the new tab is not zoomed");
    t.act(Action::Tab1);
    assert!(t.zoomed() && t.notice(), "the first tab still is");
    assert_eq!(t.shown(), 1);
}

#[test]
fn a_close_confirmation_gives_way_to_the_zoom_notice_again() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::ZoomPane);
    assert_eq!(t.notice_text(), "zoomed — 1 pane hidden");
    // First press arms the confirmation; the pane is still there.
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 2);
    assert!(t.zoomed());
    assert!(t.notice_text().contains("again to close"));
    // Not followed through: once the window lapses the tab's own
    // notice is the one that belongs on screen.
    t.app
        .notices
        .age_question(std::time::Duration::from_secs(10));
    t.app.handle_resize(t.app.screen.width, t.app.screen.height);
    assert_eq!(t.notice_text(), "zoomed — 1 pane hidden");
    // Armed again and followed through: the pane closes, zoom ends.
    t.act(Action::ClosePane);
    assert!(t.notice_text().contains("again to close"));
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 1);
    assert!(!t.zoomed() && !t.notice());
}

/// Regression (review): an arrow toward the tab's edge ended zoom in
/// the model but drew nothing, leaving the notice up and the pane's
/// full-width grid painted over its neighbor.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn an_arrow_toward_the_edge_leaves_zoom_and_redraws() {
    let Some(mut t) = split_app() else { return };
    let half = t.focus_width();
    let split_size = *t.shell(1).resizes.lock().unwrap().last().unwrap();
    let right = t.app.mux.focused_pane().unwrap().id;
    t.act(Action::ZoomPane);
    t.act(Action::FocusPaneRight);
    assert!(!t.zoomed() && !t.notice());
    assert_eq!(t.app.mux.focused_pane().unwrap().id, right);
    assert_eq!(t.focus_width(), half);
    assert_eq!(
        *t.shell(1).resizes.lock().unwrap().last().unwrap(),
        split_size
    );
}

/// The hidden pane is resized once, on return, to whatever the window
/// has become — not on every change made while it was hidden.
#[test]
fn a_hidden_pane_catches_up_with_the_window_once_on_return() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::ZoomPane);
    let hidden_before = t.resize_count(0);
    let (w, h) = (t.app.screen.width, t.app.screen.height);
    t.app.handle_resize(w - 200, h - 100);
    t.act(Action::FontBigger);
    t.act(Action::ToggleSidebar);
    assert_eq!(t.resize_count(0), hidden_before, "left alone while hidden");
    assert!(t.zoomed() && t.notice());

    t.act(Action::ZoomPane);
    assert_eq!(
        t.resize_count(0),
        hidden_before + 1,
        "resized once on return"
    );
    let left = t.shell(0).resizes.lock().unwrap().last().copied().unwrap();
    let right = t.shell(1).resizes.lock().unwrap().last().copied().unwrap();
    assert_eq!(left.1, right.1, "both panes share the new height");
}

#[test]
fn the_zoom_notice_counts_what_is_still_hidden() {
    let Some(mut t) = split_app() else { return };
    t.act(Action::SplitDown);
    t.act(Action::ZoomPane);
    assert_eq!(t.notice_text(), "zoomed — 2 panes hidden");
    t.exit(0);
    assert_eq!(t.notice_text(), "zoomed — 1 pane hidden");
}

// ---- open config ----

/// Replace the desktop opener with one that records what it was asked
/// to open and answers `result`.
fn fake_opener(
    t: &mut TestApp,
    result: fn() -> std::io::Result<()>,
) -> Arc<Mutex<Vec<std::path::PathBuf>>> {
    let opened = Arc::new(Mutex::new(Vec::new()));
    let log = opened.clone();
    t.app.open_file = Arc::new(move |path| {
        log.lock().unwrap().push(path.to_path_buf());
        result()
    });
    opened
}

#[test]
fn open_config_hands_the_config_file_to_the_desktop() {
    let Some(mut t) = TestApp::new() else { return };
    let opened = fake_opener(&mut t, || Ok(()));
    t.act(Action::OpenConfig);
    let opened = opened.lock().unwrap();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0], crate::platform::config_file());
    assert!(opened[0].ends_with("config.toml"));
    drop(opened);
    assert!(t.notice_text().contains("applies when you save"));
    assert!(
        t.notice_text().starts_with("opening"),
        "started, not known to have worked"
    );
    assert_eq!(t.written(0), "", "nothing reaches the shell");
    assert_eq!(t.input(), "", "and nothing is typed");
}

#[test]
fn open_config_works_while_a_program_owns_the_keyboard() {
    let Some(mut t) = TestApp::new() else { return };
    let opened = fake_opener(&mut t, || Ok(()));
    t.feed(0, PROMPT);
    t.feed(0, RUNNING);
    t.act(Action::OpenConfig);
    assert_eq!(opened.lock().unwrap().len(), 1);
    assert_eq!(t.written(0), "");
}

#[test]
fn a_failed_open_says_so_on_screen() {
    let Some(mut t) = TestApp::new() else { return };
    fake_opener(&mut t, || Err(std::io::Error::other("no opener here")));
    t.act(Action::OpenConfig);
    let notice = t.notice_text();
    assert!(
        notice.contains("could not open the config file"),
        "{notice}"
    );
    assert!(notice.contains("no opener here"), "{notice}");
}

/// Timed notices come down by themselves: the event loop is told
/// when to wake, and waking then clears them. (A lapsed close
/// confirmation used to stay on screen until something else redrew.)
#[test]
fn timed_notices_come_down_when_their_time_is_up() {
    use std::time::{Duration, Instant};
    let Some(mut t) = TestApp::new() else { return };
    assert_eq!(t.app.run_timers(Instant::now()), None, "nothing pending");

    fake_opener(&mut t, || Ok(()));
    t.act(Action::OpenConfig);
    let shown = t.app.notices.passing_since().unwrap();
    let deadline = shown + Duration::from_secs(4);
    assert_eq!(
        t.app.run_timers(shown),
        Some(deadline),
        "wake at the deadline"
    );
    assert!(t.notice(), "still up before its time");

    // Regression (review): another event just before the deadline
    // must not lose the wake-up...
    let just_before = deadline.checked_sub(Duration::from_micros(500)).unwrap();
    assert_eq!(t.app.run_timers(just_before), Some(deadline));
    let drawn = |t: &TestApp| t.app.renderer.as_ref().unwrap().notice().is_some();
    assert!(drawn(&t));
    // ...and at the deadline the notice is down with nothing pending.
    assert_eq!(t.app.run_timers(deadline), None);
    assert!(!drawn(&t), "taken down by the timer alone");
    assert_eq!(t.app.notice_text(deadline), None);

    // An event that lands after the deadline, with no wake-up in
    // between, takes it down as well.
    t.act(Action::OpenConfig);
    let shown = t.app.notices.passing_since().unwrap();
    assert_eq!(t.app.run_timers(shown + Duration::from_secs(9)), None);
    assert!(!drawn(&t));
}

#[test]
fn a_lapsed_close_confirmation_comes_down_by_itself() {
    use std::time::Duration;
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, PROMPT);
    t.feed(0, RUNNING);
    t.act(Action::ClosePane);
    assert!(t.notice_text().contains("again to close"));
    let armed = t.app.notices.asked_at().unwrap();
    let deadline = armed + Duration::from_secs(3);
    assert_eq!(t.app.notice_deadline(armed), Some(deadline));
    assert!(
        t.app
            .notice_text(deadline.checked_sub(Duration::from_millis(1)).unwrap())
            .is_some()
    );

    t.app.run_timers(deadline);
    assert_eq!(t.app.renderer.as_ref().unwrap().notice(), None);
    assert_eq!(t.tabs(), 1, "the timer itself closes nothing");
}

#[test]
fn a_close_confirmation_outranks_a_passing_message() {
    let Some(mut t) = TestApp::new() else { return };
    fake_opener(&mut t, || Ok(()));
    t.feed(0, PROMPT);
    t.feed(0, RUNNING);
    t.act(Action::OpenConfig);
    t.act(Action::ClosePane);
    assert!(t.notice_text().contains("again to close"));
    assert!(
        t.app.notices.passing_since().is_none(),
        "the message will not pop back up"
    );
    // A message asked for while the question is up waits behind it.
    t.act(Action::OpenConfig);
    assert!(t.notice_text().contains("again to close"));
}

#[test]
fn opening_a_missing_file_is_an_error_not_a_silent_nothing() {
    let missing = std::env::temp_dir().join("flux-test-no-such-dir/config.toml");
    let err = crate::platform::open_in_editor(&missing).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    // The file is named as the missing thing, not the opener.
    assert!(err.to_string().contains("does not exist"), "{err}");
    assert!(err.to_string().contains("config.toml"), "{err}");
}

// ---- where new shells start ----

impl TestApp {
    /// Shell `index` reports that it is in `folder` (OSC 7).
    fn cd(&mut self, index: usize, folder: &std::path::Path) {
        let report = format!("\x1b]7;file://localhost{}\x1b\\", folder.display());
        self.feed(index, report.as_bytes());
    }

    fn started_in(&self, index: usize) -> Option<std::path::PathBuf> {
        self.shell(index).spec.cwd
    }
}

/// A new tab or split opens in the focused pane's folder, as other
/// terminals do; with no folder known, the choice is the domain's.
#[test]
fn new_tabs_and_splits_open_in_the_focused_panes_folder() {
    let Some(mut t) = TestApp::new() else { return };
    let here = std::env::temp_dir();
    assert_eq!(t.started_in(0), None, "the first shell: nothing to follow");

    // No folder reported yet: nothing is asked for.
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    assert_eq!(t.started_in(1), None);

    t.cd(1, &here);
    t.act(Action::SplitRight);
    assert_eq!(t.started_in(2), Some(here.clone()), "split");
    // The new pane has focus and has reported nothing yet: a tab
    // made from it opens where that pane was started.
    t.act(Action::NewTab);
    assert_eq!(t.started_in(3), Some(here.clone()));

    t.act(Action::PrevTab);
    t.act(Action::FocusPaneLeft);
    t.act(Action::NewTab);
    assert_eq!(t.started_in(4), Some(here), "tab");
    assert!(!t.notice(), "nothing to report");
}

/// A folder that is gone is said on screen, and the shell still
/// starts.
#[test]
fn a_new_pane_beside_a_vanished_folder_still_opens_and_says_so() {
    let Some(mut t) = TestApp::new() else { return };
    t.cd(0, std::path::Path::new("/no/such/flux/folder"));
    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 2, "the split opened");
    assert_eq!(t.started_in(1), None);
    assert_eq!(
        t.notice_text(),
        "opened in the default folder — could not start in /no/such/flux/folder"
    );
}

/// A folder that is there but will not take a shell (closed to this
/// user): the shell starts in the default folder instead, and the
/// notice says so. The key used to do nothing but write to the log.
#[test]
fn a_folder_that_refuses_the_shell_falls_back_and_says_so() {
    let Some(mut t) = TestApp::new() else { return };
    let here = std::env::temp_dir();
    t.cd(0, &here);
    *t.refuse.lock().unwrap() = Refuse::Folder(here.clone());

    t.act(Action::NewTab);
    assert_eq!(t.tabs(), 2, "the tab opened");
    assert_eq!(t.started_in(1), None, "in the default folder");
    assert!(
        t.notice_text()
            .starts_with("opened in the default folder — could not start in "),
        "{}",
        t.notice_text()
    );
}

/// When no shell can be started at all, the screen says so: a key
/// that does nothing is not an answer.
#[test]
fn a_tab_or_split_that_cannot_open_says_so() {
    let Some(mut t) = TestApp::new() else { return };
    *t.refuse.lock().unwrap() = Refuse::Everything;

    t.act(Action::NewTab);
    assert_eq!(t.tabs(), 1);
    assert_eq!(t.notice_text(), "could not open a new tab: no shells today");

    t.act(Action::SplitRight);
    assert_eq!(t.panes(), 1);
    assert_eq!(
        t.notice_text(),
        "could not open a new split: no shells today"
    );
}

/// A long or odd folder name does not push the message off the line.
#[test]
fn a_path_in_a_notice_is_kept_short_and_clean() {
    use super::tabs::short_path;
    let path = |text: &str| short_path(std::path::Path::new(text));
    assert_eq!(path("/tmp/a"), "/tmp/a");
    assert_eq!(path("/tmp/a\x1b[31m\nb"), "/tmp/a[31mb");
    let long = format!("/start/{}/end", "x".repeat(500));
    let short = path(&long);
    assert_eq!(short.chars().count(), 49);
    assert!(
        short.starts_with("/start/x") && short.ends_with("x/end"),
        "{short}"
    );
    assert!(short.contains('…'));
}

// ---- the last session ----

/// A folder for one test's session, removed when dropped.
struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("flux-session-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&dir));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn dir(&self) -> &std::path::Path {
        &self.0
    }
    /// The saved layout.
    fn file(&self) -> std::path::PathBuf {
        self.0.join("last.toml")
    }
    fn saved(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap()
    }
    fn has(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }
    /// A folder inside, created.
    fn folder(&self, name: &str) -> std::path::PathBuf {
        let dir = self.0.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

impl TestApp {
    /// A Flux started with its session kept in `scratch`, up to and
    /// including its first frame: the call `initialize` makes once
    /// the renderer stands, then what a drawn frame does.
    fn launch(scratch: &Scratch) -> Option<Self> {
        let mut t = Self::launch_undrawn(scratch)?;
        t.app.confirm_restore();
        Some(t)
    }

    /// As [`Self::launch`], stopping before the first frame.
    fn launch_undrawn(scratch: &Scratch) -> Option<Self> {
        let mut t = Self::bare()?;
        t.app.open_session(scratch.dir(), (80, 24)).unwrap();
        Some(t)
    }

    /// Let a second pass with nothing happening: a pending save of
    /// the session comes due and is written.
    fn settle(&mut self) {
        let later = std::time::Instant::now() + super::session::SAVE_DELAY;
        self.app.run_timers(later);
        assert!(self.app.session_save_due.is_none());
    }

    /// Quit: what the event loop's `exiting` does.
    fn quit(mut self) {
        self.app.close_session();
    }

    /// Die without a goodbye. Nothing is saved; the kernel drops the
    /// lock, as it does for a killed process.
    fn crash(self) {
        drop(self);
    }

    fn started(&self) -> Vec<Option<std::path::PathBuf>> {
        let count = self.shells.lock().unwrap().len();
        (0..count).map(|shell| self.started_in(shell)).collect()
    }
}

/// Three tabs, the middle one split and on screen, with a shell in
/// each of `a`, `b`, `c`, `c`.
fn busy_session(scratch: &Scratch) -> Option<(TestApp, [std::path::PathBuf; 3])> {
    let folders = [
        scratch.folder("a"),
        scratch.folder("b"),
        scratch.folder("c"),
    ];
    let [a, b, c] = &folders;
    let mut t = TestApp::launch(scratch)?;
    t.cd(0, a);
    t.act(Action::NewTab);
    t.cd(1, b);
    t.act(Action::SplitRight);
    t.cd(2, c);
    t.act(Action::NewTab);
    t.cd(3, c);
    t.act(Action::PrevTab);
    t.settle();
    Some((t, folders))
}

/// Quit with tabs and a split open; launch again; the same tabs and
/// splits are there, each shell started in the folder the old one
/// was in.
#[test]
fn the_last_session_comes_back_at_launch() {
    let scratch = Scratch::new("round-trip");
    let Some((t, [a, b, c])) = busy_session(&scratch) else {
        return;
    };
    let saved = t.app.mux.layout().unwrap();
    t.quit();
    assert!(scratch.has("last.toml"));

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!((again.tabs(), again.current_tab()), (3, 1));
    assert_eq!(again.panes(), 2, "the split is back");
    assert_eq!(
        again.started(),
        [Some(a), Some(b), Some(c.clone()), Some(c)]
    );
    assert!(!again.notice(), "nothing to report");
    assert!(!scratch.has("last.toml.loading"), "loaded and done with");
    assert!(!scratch.has("last.toml.bad"));
    // The pane on screen has a real size and its shell was told it.
    assert!(again.focus_width() > 100.0);
    assert!(again.resize_count(2) > 0);
    // Before any new shell has said where it is, the picture is
    // already the one that was saved, folders and all.
    assert_eq!(again.app.mux.layout().unwrap(), saved);
}

/// The layout is saved as the tabs change and as shells change
/// folder, so a Flux that dies with no goodbye comes back as it was,
/// in the right folders, time after time.
#[test]
fn a_crash_does_not_cost_the_session_or_its_folders() {
    let scratch = Scratch::new("crash");
    let Some((mut t, [a, b, c])) = busy_session(&scratch) else {
        return;
    };
    // A `cd` and nothing else: no tab is touched afterwards.
    let moved_to = scratch.folder("d");
    t.cd(2, &moved_to);
    t.settle();
    t.crash();

    let again = TestApp::launch(&scratch).unwrap();
    assert!(
        again.app.session.is_some(),
        "the dead owner's claim is free"
    );
    assert_eq!((again.tabs(), again.current_tab()), (3, 1));
    let folders = [Some(a), Some(b), Some(moved_to), Some(c)];
    assert_eq!(again.started(), folders);
    // It dies again at once, before a single shell has reported.
    again.crash();
    assert_eq!(TestApp::launch(&scratch).unwrap().started(), folders);
}

/// A lock file left on disk by a Flux that is gone does not stand in
/// the way: only a live holder counts.
#[test]
fn a_lock_file_left_behind_is_no_claim() {
    let scratch = Scratch::new("stale-lock");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.crash();
    assert!(scratch.has("owner.lock"), "the file outlives its owner");

    let again = TestApp::launch(&scratch).unwrap();
    assert!(again.app.session.is_some());
    assert_eq!(again.tabs(), 3);
    assert!(!again.notice());
}

/// Closing the last tab ends the session: nothing is left to restore.
#[test]
fn closing_everything_leaves_no_session_behind() {
    let scratch = Scratch::new("empty");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::NewTab);
    assert!(scratch.has("last.toml"));
    t.act(Action::CloseTab);
    t.act(Action::CloseTab);
    assert_eq!(t.app.mux.tabs.len(), 0);
    t.quit();
    assert!(!scratch.has("last.toml"));

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.tabs(), 1, "a plain first tab");
    assert!(!again.notice());
}

/// Closing a tab that is not on screen is saved too.
#[test]
fn closing_a_background_tab_is_saved() {
    let scratch = Scratch::new("background");
    let Some((mut t, _)) = busy_session(&scratch) else {
        return;
    };
    let (x, y) = t.sidebar_close(2);
    t.click(x, y);
    assert_eq!(t.tabs(), 2);
    t.settle();
    t.crash();
    assert_eq!(TestApp::launch(&scratch).unwrap().tabs(), 2);
}

/// A second Flux started beside the first says it keeps no session,
/// opens no copy of the first one's tabs, and never touches the
/// saved layout: not while the first runs, not after it has quit,
/// and not when its own last tab closes.
#[test]
fn a_second_flux_never_touches_the_firsts_session() {
    let scratch = Scratch::new("second");
    let Some((first, _)) = busy_session(&scratch) else {
        return;
    };

    let mut second = TestApp::launch(&scratch).unwrap();
    assert!(second.app.session.is_none(), "the first one owns it");
    assert_eq!(second.tabs(), 1, "a plain tab, not a copy of the first");
    assert_eq!(
        second.notice_text(),
        "another Flux is running — this window's tabs will not be kept"
    );
    second.act(Action::NewTab);
    second.settle();

    first.quit();
    let saved = scratch.saved();
    // The session is free now, and the second still leaves it be.
    second.act(Action::NewTab);
    second.settle();
    assert!(second.app.session.is_none());
    assert_eq!(scratch.saved(), saved);
    for _ in 0..3 {
        second.act(Action::CloseTab);
    }
    assert_eq!(second.app.mux.tabs.len(), 0);
    second.quit();
    assert_eq!(scratch.saved(), saved);

    assert_eq!(
        TestApp::launch(&scratch).unwrap().tabs(),
        3,
        "the first's tabs"
    );
}

/// A change is written within a second, not at once: a program that
/// reports a new folder in a loop cannot make Flux flush the disk
/// without pause.
#[test]
fn saves_wait_a_moment_and_ride_together() {
    let scratch = Scratch::new("delay");
    let Some((mut t, [a, b, _])) = busy_session(&scratch) else {
        return;
    };
    let saved = scratch.saved();
    let now = std::time::Instant::now();
    for _ in 0..50 {
        t.cd(1, &a);
        t.cd(1, &b);
    }
    t.cd(1, &a);
    assert_eq!(scratch.saved(), saved, "nothing written yet");
    let due = t.app.session_save_due.expect("a save is pending");
    assert!(due <= std::time::Instant::now() + super::session::SAVE_DELAY);
    // The loop is told to wake for it, and not before.
    assert_eq!(t.app.run_timers(now), Some(due));
    assert_eq!(scratch.saved(), saved);

    assert_eq!(t.app.run_timers(due), None);
    assert_ne!(scratch.saved(), saved, "written once it was due");
}

/// `[session] restore = false`: nothing is restored, and nothing is
/// kept on disk to come back months later.
#[test]
fn restore_can_be_switched_off() {
    let scratch = Scratch::new("off");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();
    std::fs::write(scratch.dir().join("last.toml.bad"), "old").unwrap();

    let mut off = TestApp::bare().unwrap();
    off.app.config.session.restore = false;
    off.app.open_session(scratch.dir(), (80, 24)).unwrap();
    assert_eq!(off.tabs(), 1, "a plain first tab");
    assert!(!scratch.has("last.toml"), "the old layout is not kept");
    assert!(!scratch.has("last.toml.bad"), "nor an older bad one");
    off.act(Action::NewTab);
    off.quit();
    assert!(!scratch.has("last.toml"));
}

/// A file that is not a layout: say so, start fresh, and keep the
/// file aside for a look.
#[test]
fn a_broken_session_file_is_reported_and_set_aside() {
    let scratch = Scratch::new("broken");
    std::fs::write(scratch.file(), "version = 1\ncurrent_tab = 7\ntabs = []\n").unwrap();
    let Some(t) = TestApp::launch(&scratch) else {
        return;
    };
    assert_eq!(t.tabs(), 1, "a plain first tab");
    assert_eq!(
        t.notice_text(),
        "last session not restored (kept as last.toml.bad): the layout has no tabs"
    );
    assert!(scratch.has("last.toml.bad"));
    assert!(!scratch.has("last.toml.loading"));
    // The plain tab is the session now.
    assert!(scratch.has("last.toml"));
}

/// A layout Flux died loading, before it had drawn a frame with it,
/// is not tried a second time. One it did draw is.
#[test]
fn a_layout_flux_died_loading_is_met_only_once() {
    let scratch = Scratch::new("loading");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();

    // Restored, shells started, layout saved again; then it dies
    // before the first frame.
    let dying = TestApp::launch_undrawn(&scratch).unwrap();
    assert_eq!(dying.tabs(), 3);
    assert!(scratch.has("last.toml.loading"), "the mark is still up");
    dying.crash();

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.tabs(), 1, "not tried again");
    assert_eq!(
        again.notice_text(),
        "last session not restored (kept as last.toml.bad): \
         Flux stopped while loading it last time"
    );
    assert!(scratch.has("last.toml.bad"));
    assert!(!scratch.has("last.toml.loading"));
    again.crash();
    assert_eq!(TestApp::launch(&scratch).unwrap().tabs(), 1);
}

/// A clean quit proves Flux survived the tabs it restored, drawn
/// frame or not: the mark comes down and the session comes back.
#[test]
fn a_clean_quit_before_the_first_frame_keeps_the_session() {
    let scratch = Scratch::new("undrawn-quit");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();

    let undrawn = TestApp::launch_undrawn(&scratch).unwrap();
    assert!(scratch.has("last.toml.loading"));
    undrawn.quit();
    assert!(!scratch.has("last.toml.loading"));

    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!(again.tabs(), 3);
    assert!(!again.notice());
}

/// A folder deleted since the save, and one that refuses the shell,
/// each cost that pane its folder, not the session.
#[test]
fn folders_that_cannot_be_used_do_not_cost_the_session() {
    let scratch = Scratch::new("gone");
    let Some((t, [a, b, c])) = busy_session(&scratch) else {
        return;
    };
    t.quit();
    std::fs::remove_dir_all(&a).unwrap();

    let mut again = TestApp::bare().unwrap();
    *again.refuse.lock().unwrap() = Refuse::Folder(b);
    again.app.open_session(scratch.dir(), (80, 24)).unwrap();
    assert_eq!(again.tabs(), 3);
    assert_eq!(again.started(), [None, None, Some(c.clone()), Some(c)]);
    assert_eq!(
        again.notice_text(),
        "session restored — 2 folders could not be used; those panes opened in the default folder"
    );
}

/// If no shell will start, the session is not half-restored: the
/// failure is reported, and the layout is kept aside, not lost.
#[test]
fn a_restore_that_cannot_start_its_shells_is_reported() {
    let scratch = Scratch::new("refused");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();

    let mut again = TestApp::bare().unwrap();
    *again.refuse.lock().unwrap() = Refuse::Everything;
    let opened = again.app.open_session(scratch.dir(), (80, 24));
    assert!(opened.is_err(), "not even a plain tab could open");
    assert_eq!(again.app.mux.tabs.len(), 0);
    again.app.refresh_notice();
    assert_eq!(
        again.notice_text(),
        "last session not restored (kept as last.toml.bad): no shells today"
    );
    // What `exiting` does after a failed launch.
    again.quit();
    assert!(
        scratch.has("last.toml.bad"),
        "the layout is kept for a look"
    );
}

/// A Flux that never got as far as opening a session (its window or
/// renderer failed) leaves the saved one exactly as it was.
#[test]
fn a_launch_that_fails_early_leaves_the_session_alone() {
    let scratch = Scratch::new("early");
    let Some((t, _)) = busy_session(&scratch) else {
        return;
    };
    t.quit();
    let saved = scratch.saved();

    let failed = TestApp::bare().unwrap();
    failed.quit();
    assert_eq!(scratch.saved(), saved);
}

/// A save that fails says so once, and leaves the last good layout
/// where it was.
#[test]
fn a_failed_save_is_said_once_and_keeps_the_last_good_layout() {
    let scratch = Scratch::new("save-fails");
    let Some((mut t, _)) = busy_session(&scratch) else {
        return;
    };
    let saved = scratch.saved();
    // A folder where the partial file must go: the write fails.
    std::fs::create_dir(scratch.dir().join("last.toml.partial")).unwrap();

    t.act(Action::NewTab);
    t.settle();
    assert_eq!(t.notice_text(), "could not save the session — see the log");
    assert_eq!(scratch.saved(), saved);
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.act(Action::NewTab);
    t.settle();
    assert!(!t.notice(), "said once, not at every change");

    // Saving works again: the layout catches up.
    std::fs::remove_dir(scratch.dir().join("last.toml.partial")).unwrap();
    t.act(Action::NewTab);
    t.settle();
    assert_ne!(scratch.saved(), saved);
}

// ---- themes ----

/// A theme named in the config colors the window and every pane.
#[test]
fn the_named_theme_colors_the_window_and_its_panes() {
    let Some(t) = TestApp::themed("catppuccin-latte") else {
        return;
    };
    let latte = crate::theme::Themes::built_in()
        .load("catppuccin-latte")
        .unwrap()
        .theme;
    assert_eq!(t.app.theme, latte);
    assert!(t.app.theme_problems.is_empty());
    assert!(!t.notice());
    // Drawn: an empty stretch of the pane is the theme's background.
    let mut t = t;
    t.app.update_display();
    let frame = t.app.renderer.as_mut().unwrap().capture().unwrap();
    let pixel = frame.pixel(1500, 500);
    let want = latte.background;
    let near = |got: u8, want: f32| (f32::from(got) - want * 255.0).abs() <= 1.5;
    assert!(
        near(pixel[0], want.r) && near(pixel[1], want.g) && near(pixel[2], want.b),
        "{pixel:?} is not {want:?}"
    );
}

/// A theme that is not there: the default look, and a notice that
/// leads with what is wrong and fits on its line, list of names and
/// all.
#[test]
fn a_theme_that_is_not_there_is_said_on_screen() {
    let Some(mut t) = TestApp::themed("tokio-night") else {
        return;
    };
    assert_eq!(t.app.theme, flux_types::ResolvedTheme::default());
    t.app.report_theme_problems();
    assert_eq!(
        t.notice_text(),
        "no theme called \"tokio-night\" (there are: tokyo-night-storm, tokyo-night, tokyo-night-day, toky…"
    );
    assert!(t.notice_text().chars().count() <= 96);
}

/// A theme of the user's own, from their themes folder, colors the
/// app; a mistake in it is shown with the count of the rest.
#[test]
fn a_users_own_theme_is_used_and_its_mistakes_are_counted() {
    let scratch = Scratch::new("own-theme");
    std::fs::write(
        scratch.dir().join("paper.toml"),
        "background = \"#fafafa\"\nforeground = \"#111111\"\nred = \"tomato\"\ngreen = 3\n",
    )
    .unwrap();
    let Some(mut t) = TestApp::bare_with(|config| config.theme.name = Some("paper".into())) else {
        return;
    };
    assert_eq!(
        t.app.theme_problems.len(),
        1,
        "not found among the built-ins"
    );

    t.app
        .use_themes(crate::theme::Themes::with_dir(scratch.dir().to_path_buf()));
    assert_eq!(
        t.app.theme.background,
        flux_types::Color::from_hex("#fafafa").unwrap()
    );
    t.app.new_tab();
    t.app.report_theme_problems();
    assert_eq!(
        t.notice_text(),
        "theme paper: `red`: \"tomato\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\" (+1 more in the log)"
    );
}

/// A theme fault at launch waits its turn behind a notice about the
/// session: neither is lost.
#[test]
fn a_theme_notice_waits_behind_a_session_notice() {
    let Some(mut t) = TestApp::themed("tokio-night") else {
        return;
    };
    t.app.flash_notice(
        "another Flux is running".into(),
        flux_renderer::NoticeTone::Info,
    );
    t.app.report_theme_problems();
    assert_eq!(
        t.notice_text(),
        "another Flux is running",
        "first come, first shown"
    );

    // Its time passes; the theme's turn comes with no key pressed.
    let shown = t.app.notices.passing_since().unwrap();
    let later = shown + crate::notices::FLASH_WINDOW;
    let wake = t.app.run_timers(later);
    let drawn = t
        .app
        .renderer
        .as_ref()
        .unwrap()
        .notice()
        .unwrap()
        .to_string();
    assert!(
        drawn.starts_with("no theme called \"tokio-night\""),
        "{drawn}"
    );
    assert_eq!(
        wake,
        Some(later + crate::notices::FLASH_WINDOW),
        "and it lapses in turn"
    );
    assert!(t.app.notices.waiting().is_empty());
}

// ---- changes picked up while running ----

const SHIPPED_CONFIG: &str = include_str!("../../../../resources/default-config.toml");

impl TestApp {
    /// An app following a config file in `scratch`, which holds the
    /// shipped config, with `scratch` as its themes folder too.
    fn watching(scratch: &Scratch) -> Option<Self> {
        let mut t = Self::new()?;
        std::fs::write(scratch.dir().join("config.toml"), SHIPPED_CONFIG).unwrap();
        t.app
            .use_themes(crate::theme::Themes::with_dir(scratch.dir().to_path_buf()));
        t.app.watch_config(scratch.dir().join("config.toml"));
        Some(t)
    }

    /// The moment Flux next looks at its files comes: it looks.
    /// (The alarm is brought forward to now, not the clock put
    /// ahead: notices are timed by the real clock.)
    fn look(&mut self) {
        let now = std::time::Instant::now();
        self.app.watch.as_mut().unwrap().due = now;
        self.app.run_timers(now);
    }

    /// The color drawn in an empty stretch of the pane.
    fn pane_color(&mut self) -> [u8; 4] {
        self.app.update_display();
        let frame = self.app.renderer.as_mut().unwrap().capture().unwrap();
        frame.pixel(1500, 500)
    }
}

fn shipped_config_with(change: &str, to: &str) -> String {
    assert!(
        SHIPPED_CONFIG.contains(change),
        "{change:?} is in the shipped config"
    );
    SHIPPED_CONFIG.replacen(change, to, 1)
}

fn rgb(color: flux_types::Color) -> [u8; 4] {
    let byte = |v: f32| num::u8_from_f32((v * 255.0).round());
    [byte(color.r), byte(color.g), byte(color.b), 255]
}

/// Save the config with another theme named: the open window takes
/// it within a second, old output and chrome included, and says so.
#[test]
fn saving_the_config_with_another_theme_recolors_the_open_window() {
    let scratch = Scratch::new("live-theme");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let storm = t.app.theme.clone();
    assert_eq!(t.pane_color(), rgb(storm.background));
    t.act(Action::NewTab);
    t.act(Action::PrevTab);

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    // Not before it is time to look.
    let due = t.app.watch.as_ref().unwrap().due;
    t.app.run_timers(
        due.checked_sub(std::time::Duration::from_millis(1))
            .unwrap(),
    );
    assert_eq!(t.app.theme, storm);

    t.look();
    let latte = crate::theme::Themes::built_in()
        .load("catppuccin-latte")
        .unwrap()
        .theme;
    assert_eq!(t.app.theme, latte);
    assert_eq!(t.pane_color(), rgb(latte.background));
    assert_eq!(t.notice_text(), "theme applied: catppuccin-latte");
    // The sidebar was redrawn in the new colors (its cache was not
    // trusted), and a pane in a tab not on screen has them too.
    let frame = t.app.renderer.as_mut().unwrap().capture().unwrap();
    assert_eq!(frame.pixel(200, 900), rgb(latte.ui.tab_bg));
    t.act(Action::NextTab);
    assert_eq!(t.pane_color(), rgb(latte.background));

    // Nothing changed since: looking again does nothing.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.look();
    assert!(!t.notice());
}

/// A theme of the user's own is followed too: save a color, see it.
/// A mistake saved into it is said; the fix is confirmed.
#[test]
fn editing_your_own_theme_file_shows_as_you_save() {
    let scratch = Scratch::new("live-own");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let own = scratch.dir().join("paper.toml");
    std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("name = \"tokyo-night-storm\"", "name = \"paper\""),
    )
    .unwrap();
    t.look();
    assert_eq!(t.pane_color(), [0xfa, 0xfa, 0xfa, 255]);
    assert_eq!(t.notice_text(), "theme applied: paper");

    std::fs::write(&own, "background = \"#eeeedd\"\nforeground = \"#111111\"\n").unwrap();
    t.look();
    assert_eq!(t.pane_color(), [0xee, 0xee, 0xdd, 255]);

    std::fs::write(
        &own,
        "background = \"#eeeedd\"\nforeground = \"#111111\"\nred = \"tomato\"\n",
    )
    .unwrap();
    t.look();
    assert_eq!(
        t.notice_text(),
        "theme paper: `red`: \"tomato\" is not a color; write \"#rrggbb\" or \"#rrggbbaa\""
    );
    assert_eq!(
        t.pane_color(),
        [0xee, 0xee, 0xdd, 255],
        "the rest still applies"
    );

    std::fs::write(
        &own,
        "background = \"#eeeedd\"\nforeground = \"#111111\"\nred = \"#cc0000\"\n",
    )
    .unwrap();
    t.look();
    assert_eq!(t.notice_text(), "theme applied: paper");

    // A file that stops being a theme at all: the default look, said.
    std::fs::write(&own, "background = \n").unwrap();
    t.look();
    assert!(
        t.notice_text()
            .starts_with("theme paper: not valid TOML (line 1)"),
        "{}",
        t.notice_text()
    );
    assert_eq!(t.app.theme, flux_types::ResolvedTheme::default());
}

/// A config saved with a mistake changes nothing and is left as it
/// was saved: it is being edited, not replaced.
#[test]
fn a_config_saved_with_a_mistake_changes_nothing() {
    let scratch = Scratch::new("live-broken");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.theme.clone();
    let broken = "[theme]\nname = \"catppuccin-latte\nsize = 3\n";
    std::fs::write(scratch.dir().join("config.toml"), broken).unwrap();
    t.look();
    assert_eq!(t.app.theme, before);
    assert!(
        t.notice_text().starts_with("config not applied — line 2: "),
        "{}",
        t.notice_text()
    );
    assert_eq!(
        std::fs::read_to_string(scratch.dir().join("config.toml")).unwrap(),
        broken
    );
    assert!(!scratch.has("config.toml.bak"));

    // Mended: taken in.
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("name = \"tokyo-night-storm\"", "name = \"tokyo-night\""),
    )
    .unwrap();
    t.look();
    assert_eq!(t.notice_text(), "theme applied: tokyo-night");
}

/// A setting the window can change as it runs is applied when the
/// config is saved, and Flux says so; a theme change saved with it
/// is applied too, and has its say first.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_saved_setting_is_applied_to_the_running_window() {
    let scratch = Scratch::new("live-rest");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let cols = t.app.mux.focused_pane().unwrap().terminal.cols();
    let both = shipped_config_with("name = \"tokyo-night-storm\"", "name = \"tokyo-night\"")
        .replacen("width = 230", "width = 300", 1)
        .replacen("size = 14.0", "size = 18.0", 1);
    std::fs::write(scratch.dir().join("config.toml"), both).unwrap();
    t.look();
    assert_eq!(t.app.config.sidebar.width, 300.0);
    assert_eq!(t.app.sidebar_width_px(), 300.0 * t.app.screen.scale);
    assert_eq!(t.app.font_size, 18.0, "the text is drawn at the new size");
    assert!(
        t.app.mux.focused_pane().unwrap().terminal.cols() < cols,
        "and the pane is fitted to it"
    );
    assert_eq!(
        t.app.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night")
            .unwrap()
            .theme
    );
    // The theme's word first; the other notice in turn behind it.
    assert_eq!(t.notice_text(), "theme applied: tokyo-night");
    assert_eq!(
        t.app.notices.waiting().first().copied(),
        Some("config applied")
    );
}

/// A setting the window cannot change as it runs waits for the next
/// launch, and Flux says so — also when it is saved together with
/// one that is applied.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn settings_that_cannot_change_live_wait_and_flux_says_so() {
    let scratch = Scratch::new("live-waits");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let title = t.app.config.window.title.clone();
    let both = SHIPPED_CONFIG
        .replacen("title = \"Flux", "title = \"Mine", 1)
        .replacen("width = 230", "width = 300", 1);
    assert_ne!(both, SHIPPED_CONFIG);
    std::fs::write(scratch.dir().join("config.toml"), both).unwrap();
    t.look();
    assert_eq!(
        t.app.config.window.title, title,
        "not until the next launch"
    );
    assert_eq!(t.app.config.sidebar.width, 300.0, "applied all the same");
    assert_eq!(
        t.notice_text(),
        "config saved — some changes take effect at the next launch"
    );
}

/// The files are looked at once a second and the loop is told when.
#[test]
fn the_files_are_looked_at_once_a_second() {
    let scratch = Scratch::new("live-poll");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let due = t.app.watch.as_ref().unwrap().due;
    assert_eq!(
        t.app
            .run_timers(due.checked_sub(crate::watch::POLL / 2).unwrap()),
        Some(due)
    );
    assert_eq!(t.app.run_timers(due), Some(due + crate::watch::POLL));
    // An app that follows no file sets no such alarm.
    let mut plain = TestApp::new().unwrap();
    assert_eq!(plain.app.run_timers(std::time::Instant::now()), None);
}

/// Custom keys in the config (a table whose order is not fixed) do
/// not make a theme-only save read as a change to other settings.
#[test]
fn a_config_with_custom_keys_still_reads_a_theme_save_as_just_that() {
    let scratch = Scratch::new("live-keys");
    let keys = "[keys]\nnew_tab = \"cmd+t\"\nclose_tab = \"cmd+shift+w\"\nnext_tab = \"cmd+]\"\n\
                prev_tab = \"cmd+[\"\nsplit_right = \"cmd+enter\"\ncopy = \"cmd+c\"\n";
    let with_keys = SHIPPED_CONFIG.replacen("[keys]\n", keys, 1);
    assert_ne!(with_keys, SHIPPED_CONFIG);
    for round in 0..5 {
        let Some(mut t) = TestApp::bare_with(|config| {
            *config = FluxConfig::from_str_for_test(&with_keys).unwrap();
        }) else {
            return;
        };
        t.app.new_tab();
        std::fs::write(scratch.dir().join("config.toml"), &with_keys).unwrap();
        t.app.watch_config(scratch.dir().join("config.toml"));
        std::fs::write(
            scratch.dir().join("config.toml"),
            with_keys.replacen("name = \"tokyo-night-storm\"", "name = \"tokyo-night\"", 1),
        )
        .unwrap();
        t.look();
        assert_eq!(
            t.notice_text(),
            "theme applied: tokyo-night",
            "round {round}"
        );
        assert!(t.app.notices.waiting().is_empty(), "round {round}");
    }
}

/// `alt_screen_background` sits under [theme] and is applied live;
/// a save that changes nothing on screen confirms nothing.
#[test]
fn the_padding_rule_applies_live_and_nothing_is_confirmed_for_nothing() {
    let scratch = Scratch::new("live-alt");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let policy = |t: &TestApp| t.app.renderer.as_ref().unwrap().alt_bg_policy();
    assert_eq!(policy(&t), flux_renderer::AltBgPolicy::Sync);
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "# alt_screen_background = \"sync\"",
            "alt_screen_background = \"theme\"",
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(policy(&t), flux_renderer::AltBgPolicy::Theme);
    assert_eq!(t.notice_text(), "theme applied: tokyo-night-storm");

    // A color key that is ignored while a theme is named: the file
    // changed, the screen did not, and Flux does not say it did.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "# alt_screen_background = \"sync\"",
            "alt_screen_background = \"theme\"\nbackground = \"#123456\"",
        ),
    )
    .unwrap();
    t.look();
    assert!(!t.notice(), "{:?}", t.app.notices);
}

/// The config and the theme's own file saved in the same second:
/// both are taken in.
#[test]
fn a_theme_file_and_the_config_saved_together_are_both_taken_in() {
    let scratch = Scratch::new("live-both");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let own = scratch.dir().join("paper.toml");
    std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
    let paper = shipped_config_with("name = \"tokyo-night-storm\"", "name = \"paper\"");
    std::fs::write(scratch.dir().join("config.toml"), &paper).unwrap();
    t.look();
    assert_eq!(t.pane_color(), [0xfa, 0xfa, 0xfa, 255]);

    std::fs::write(&own, "background = \"#ddeeff\"\nforeground = \"#111111\"\n").unwrap();
    std::fs::write(
        scratch.dir().join("config.toml"),
        paper.replacen("width = 230", "width = 300", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(
        t.pane_color(),
        [0xdd, 0xee, 0xff, 255],
        "the theme file's change"
    );
    assert_eq!(t.notice_text(), "theme applied: paper");
    assert_eq!(
        t.app.notices.waiting().len(),
        1,
        "the other notice waits its turn"
    );
}

/// A theme fault and a change to another setting in one save: the
/// fault is shown, and the other notice waits behind it.
#[test]
fn a_theme_fault_is_not_lost_behind_the_next_launch_notice() {
    let scratch = Scratch::new("live-fault");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let both = shipped_config_with("name = \"tokyo-night-storm\"", "name = \"no-such\"").replacen(
        "width = 230",
        "width = 300",
        1,
    );
    std::fs::write(scratch.dir().join("config.toml"), both).unwrap();
    t.look();
    assert!(
        t.notice_text().starts_with("no theme called \"no-such\""),
        "{}",
        t.notice_text()
    );
    assert_eq!(
        t.app.notices.waiting().first().copied(),
        Some("config applied")
    );
}

/// A setting outside [theme] changed once is said once: later theme
/// saves are confirmed as theme saves.
#[test]
fn a_setting_is_reported_once_not_at_every_later_save() {
    let scratch = Scratch::new("live-once");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let wider = SHIPPED_CONFIG.replacen("width = 230", "width = 300", 1);
    std::fs::write(scratch.dir().join("config.toml"), &wider).unwrap();
    t.look();
    assert_eq!(t.notice_text(), "config applied");

    std::fs::write(
        scratch.dir().join("config.toml"),
        wider.replacen("name = \"tokyo-night-storm\"", "name = \"tokyo-night\"", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(t.notice_text(), "theme applied: tokyo-night");
    assert!(t.app.notices.waiting().is_empty());
}

/// Under a full-screen program, the window's edge takes the new
/// theme at once: the color the old theme had settled on is dropped.
#[test]
fn the_edge_under_a_full_screen_program_takes_the_new_theme() {
    let scratch = Scratch::new("live-edge");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // A program on the alternate screen, painted in the theme's own
    // background (as vim is with no color scheme of its own).
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[2J\x1b[Hfull screen\r\n");
    for _ in 0..4 {
        t.app.update_display();
    }
    let edge = |t: &mut TestApp| {
        let frame = t.app.renderer.as_mut().unwrap().capture().unwrap();
        frame.pixel(1596, 996)
    };
    let storm = t.app.theme.background;
    assert_eq!(edge(&mut t), rgb(storm));

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    t.look();
    let latte = t.app.theme.background;
    assert_ne!(latte, storm);
    assert_eq!(
        edge(&mut t),
        rgb(latte),
        "no frame of the old color is left"
    );
}

// ---- the theme picker ----

impl TestApp {
    fn config_text(scratch: &Scratch) -> String {
        std::fs::read_to_string(scratch.dir().join("config.toml")).unwrap()
    }

    fn picker_open(&self) -> bool {
        matches!(self.app.popup, PopupState::Themes)
    }
}

/// Moving through the picker shows each theme in the live window.
/// It is a preview: the config is untouched, and Esc puts back the
/// theme that was there.
#[test]
fn the_picker_previews_as_you_move_and_esc_puts_the_old_theme_back() {
    let scratch = Scratch::new("picker-preview");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let storm = t.app.theme.clone();

    t.act(Action::PickTheme);
    assert!(t.picker_open());
    assert_eq!(t.app.theme, storm, "it opens on the theme in use");

    moving_down_the_list_previews_each_theme(&mut t);
    assert_eq!(
        TestApp::config_text(&scratch),
        SHIPPED_CONFIG,
        "only a preview"
    );
    esc_puts_the_old_theme_back(&mut t, &scratch, &storm);
}

/// The built-in theme called `name`.
fn built_in_theme(name: &str) -> flux_types::ResolvedTheme {
    crate::theme::Themes::built_in().load(name).unwrap().theme
}

/// Each row moved onto is the theme the window wears, down to the
/// last row and no further.
fn moving_down_the_list_previews_each_theme(t: &mut TestApp) {
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.app.theme, built_in_theme("tokyo-night"));
    assert_eq!(
        t.pane_color(),
        rgb(built_in_theme("tokyo-night").background)
    );
    let latte = crate::theme::BUILT_IN
        .iter()
        .position(|(name, _)| *name == "catppuccin-latte")
        .unwrap();
    for _ in 1..latte {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(t.app.theme, built_in_theme("catppuccin-latte"));
    // The window behind the list is not dimmed: its far corner is
    // the theme's own sidebar color.
    let frame = t.app.renderer.as_mut().unwrap().capture().unwrap();
    assert_eq!(
        frame.pixel(20, 980),
        rgb(built_in_theme("catppuccin-latte").ui.tab_bg)
    );
    // Past the end stays on the last.
    let last = crate::theme::BUILT_IN.last().unwrap().0;
    for _ in 0..crate::theme::BUILT_IN.len() {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(t.app.theme, built_in_theme(last));
}

/// Esc closes the picker with the theme, the pane and the config as
/// they were, and nothing is picked up as a change afterwards.
fn esc_puts_the_old_theme_back(
    t: &mut TestApp,
    scratch: &Scratch,
    storm: &flux_types::ResolvedTheme,
) {
    t.key(NamedKey::Escape);
    assert!(!t.picker_open());
    assert_eq!(t.app.theme, *storm);
    assert_eq!(t.pane_color(), rgb(storm.background));
    assert_eq!(TestApp::config_text(scratch), SHIPPED_CONFIG);
    assert!(!t.notice());
    // And nothing is picked up as a change afterwards.
    t.look();
    assert_eq!(t.app.theme, *storm);
}

/// Enter keeps the highlighted theme: in the window, and as one
/// changed line in the config, comments and all else untouched.
#[test]
fn enter_keeps_the_theme_and_writes_one_line_of_the_config() {
    let scratch = Scratch::new("picker-keep");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::PickTheme);
    t.type_text("latte");
    t.key(NamedKey::Enter);
    assert!(!t.picker_open());
    let latte = crate::theme::Themes::built_in()
        .load("catppuccin-latte")
        .unwrap()
        .theme;
    assert_eq!(t.app.theme, latte);
    assert_eq!(t.app.config.theme.name.as_deref(), Some("catppuccin-latte"));
    assert_eq!(
        TestApp::config_text(&scratch),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\""
        )
    );
    assert_eq!(t.notice_text(), "theme: Catppuccin Latte");

    // Flux wrote the file itself: the next look does not take it for
    // an edit and announce the theme a second time.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.look();
    assert!(!t.notice());
    assert_eq!(t.app.theme, latte);

    // Opened again, the picker starts on it and marks it.
    t.act(Action::PickTheme);
    assert_eq!(
        t.app.theme_picker.picked().unwrap().name,
        "catppuccin-latte"
    );
    assert_eq!(
        t.app.theme_picker.current.as_deref(),
        Some("catppuccin-latte")
    );
}

/// Typing narrows the list and shows the best match; with no match
/// the theme from before is on show, and Enter keeps nothing.
#[test]
fn typing_in_the_picker_shows_the_best_match_or_the_old_theme() {
    let scratch = Scratch::new("picker-type");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let storm = t.app.theme.clone();
    t.act(Action::PickTheme);
    t.type_text("day");
    assert_eq!(
        t.app.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night-day")
            .unwrap()
            .theme
    );
    t.type_text("zzz");
    assert_eq!(t.app.theme, storm, "nothing matches: nothing new on show");
    t.key(NamedKey::Enter);
    assert!(!t.picker_open());
    assert_eq!(t.app.theme, storm);
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// Every other way out of the picker is a way back to the old theme:
/// a click, the picker's own key, or switching to another overlay.
#[test]
fn leaving_the_picker_any_other_way_puts_the_old_theme_back() {
    let Some(mut t) = TestApp::new() else { return };
    let storm = t.app.theme.clone();
    let preview = |t: &mut TestApp| {
        t.act(Action::PickTheme);
        t.key(NamedKey::ArrowDown);
        assert_ne!(t.app.theme, storm);
    };

    preview(&mut t);
    let (x, y) = t.in_pane();
    t.click(x, y);
    assert!(!t.picker_open());
    assert_eq!(t.app.theme, storm, "a click");

    preview(&mut t);
    t.act(Action::PickTheme);
    assert!(!t.picker_open());
    assert_eq!(t.app.theme, storm, "its own key");

    preview(&mut t);
    t.act(Action::CommandPalette);
    assert!(matches!(t.app.popup, PopupState::Palette));
    assert_eq!(t.app.theme, storm, "another overlay");
    t.key(NamedKey::Escape);

    preview(&mut t);
    t.act(Action::ShowShortcuts);
    assert_eq!(t.app.theme, storm, "the cheat sheet");
}

/// The picker is reached from the palette by name, and with no
/// config file to write, Enter still changes the window.
#[test]
fn the_picker_opens_from_the_palette() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("change theme");
    t.key(NamedKey::Enter);
    assert!(t.picker_open());
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night")
            .unwrap()
            .theme
    );
    assert_eq!(t.app.config.theme.name.as_deref(), Some("tokyo-night"));
}

/// If the config cannot be written, the theme is kept for the window
/// and Flux says the choice will not last.
#[test]
fn a_config_that_cannot_be_written_is_said() {
    let scratch = Scratch::new("picker-readonly");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // The user has made the config read-only: it is not written over.
    let config = scratch.dir().join("config.toml");
    let mut locked = std::fs::metadata(&config).unwrap().permissions();
    locked.set_readonly(true);
    std::fs::set_permissions(&config, locked).unwrap();
    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.theme,
        crate::theme::Themes::built_in()
            .load("tokyo-night")
            .unwrap()
            .theme
    );
    assert_eq!(
        t.notice_text(),
        "theme kept for this window only — the config could not be written"
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// A config saved while the picker is open is taken in underneath
/// it: Esc then shows the theme the config now names, not the one
/// from before the save.
#[test]
fn a_config_saved_while_the_picker_is_open_is_what_esc_goes_back_to() {
    let scratch = Scratch::new("picker-config-saved");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let themes = crate::theme::Themes::built_in();
    let of = |name: &str| themes.load(name).unwrap().theme;
    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.app.theme, of("tokyo-night"), "the preview");

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    t.look();
    assert!(t.picker_open());
    assert_eq!(
        t.app.theme,
        of("tokyo-night"),
        "the preview is not painted over"
    );
    assert!(!t.notice(), "nothing is announced over the picker");
    assert_eq!(
        t.app.theme_picker.current.as_deref(),
        Some("catppuccin-latte")
    );

    t.key(NamedKey::Escape);
    assert_eq!(
        t.app.theme,
        of("catppuccin-latte"),
        "what the config now says"
    );
    assert_eq!(t.app.config.theme.name.as_deref(), Some("catppuccin-latte"));
}

/// The user's own theme saved while the picker is open: the preview
/// follows the file, and Enter keeps the new colors, not the copy
/// read when the picker opened.
#[test]
fn a_theme_file_saved_while_the_picker_is_open_is_what_enter_keeps() {
    let scratch = Scratch::new("picker-theme-saved");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let own = scratch.dir().join("paper.toml");
    std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("name = \"tokyo-night-storm\"", "name = \"paper\""),
    )
    .unwrap();
    t.look();
    assert_eq!(t.pane_color(), [0xfa, 0xfa, 0xfa, 255]);

    t.act(Action::PickTheme);
    assert_eq!(t.app.theme_picker.picked().unwrap().name, "paper");
    std::fs::write(&own, "background = \"#102030\"\nforeground = \"#eeeeee\"\n").unwrap();
    t.look();
    assert_eq!(
        t.pane_color(),
        [0x10, 0x20, 0x30, 255],
        "the preview follows the file"
    );
    t.key(NamedKey::Enter);
    assert_eq!(
        t.pane_color(),
        [0x10, 0x20, 0x30, 255],
        "and Enter keeps it"
    );

    // Saved once more before Enter in a later visit, unseen: Enter
    // still keeps what the file holds.
    t.act(Action::PickTheme);
    std::fs::write(&own, "background = \"#203040\"\nforeground = \"#eeeeee\"\n").unwrap();
    t.key(NamedKey::Enter);
    assert_eq!(t.pane_color(), [0x20, 0x30, 0x40, 255]);
}

/// With colors set in the config itself and no theme named, opening
/// the picker changes nothing until the first move.
#[test]
fn opening_the_picker_with_no_theme_named_changes_nothing_by_itself() {
    // The shipped config as it was before themes had files: colors
    // in the config, and no name.
    let old_style = shipped_config_with(
        "name = \"tokyo-night-storm\"",
        "background = \"#101820\"\nforeground = \"#f0f0f0\"",
    );
    let Some(mut t) = TestApp::bare_with(|config| {
        *config = FluxConfig::from_str_for_test(&old_style).unwrap();
    }) else {
        return;
    };
    t.app.new_tab();
    let own = t.app.theme.clone();
    assert_eq!(
        own.background,
        flux_types::Color::from_hex("#101820").unwrap()
    );

    t.act(Action::PickTheme);
    assert_eq!(t.app.theme, own, "opening is not a choice");
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.theme, own,
        "Enter with nothing highlighted keeps nothing"
    );
    assert_eq!(t.app.config.theme.name, None);

    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    let first = crate::theme::Themes::built_in()
        .load("tokyo-night-storm")
        .unwrap()
        .theme;
    assert_eq!(t.app.theme, first, "the first theme on the list");
    t.key(NamedKey::Escape);
    assert_eq!(t.app.theme, own);
}

/// A change to the padding rule alone shows on screen at once, not
/// when the program next prints.
#[test]
fn a_change_to_the_padding_rule_alone_is_drawn_at_once() {
    let scratch = Scratch::new("live-alt-drawn");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // A full-screen program with a red background: under "sync" the
    // window's edge takes its red.
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[41m\x1b[2J\x1b[Hred\r\n");
    for _ in 0..4 {
        t.app.update_display();
    }
    let edge = |t: &mut TestApp| {
        let frame = t.app.renderer.as_mut().unwrap().capture().unwrap();
        frame.pixel(1596, 996)
    };
    let theme = rgb(t.app.theme.background);
    assert_ne!(edge(&mut t), theme, "the program's red");

    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "# alt_screen_background = \"sync\"",
            "alt_screen_background = \"theme\"",
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(
        edge(&mut t),
        theme,
        "the theme's background, with no further output"
    );
}

/// A fault in the theme that turns up while the picker is open is
/// said when the picker closes, not lost behind it.
#[test]
fn a_theme_fault_found_while_the_picker_is_open_is_said_when_it_closes() {
    let scratch = Scratch::new("picker-fault");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("name = \"tokyo-night-storm\"", "name = \"no-such\""),
    )
    .unwrap();
    t.look();
    assert!(!t.notice(), "not over the picker");
    t.key(NamedKey::Escape);
    assert!(
        t.notice_text().starts_with("no theme called \"no-such\""),
        "{}",
        t.notice_text()
    );
}

/// A theme whose file was deleted while the picker was open: Enter
/// says so and does not write its name into the config.
#[test]
fn enter_on_a_theme_whose_file_has_gone_writes_nothing() {
    let scratch = Scratch::new("picker-gone");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let own = scratch.dir().join("paper.toml");
    std::fs::write(&own, "background = \"#fafafa\"\nforeground = \"#111111\"\n").unwrap();
    t.act(Action::PickTheme);
    t.type_text("paper");
    assert_eq!(t.app.theme_picker.picked().unwrap().name, "paper");
    std::fs::remove_file(&own).unwrap();
    t.key(NamedKey::Enter);
    assert!(
        t.notice_text().starts_with("no theme called \"paper\""),
        "{}",
        t.notice_text()
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

// ---- notices, as seen by eye ----

/// "This pane" in a close warning means a pane of the tab on screen:
/// moving to another tab takes the warning down and disarms it.
#[test]
fn a_pane_close_warning_does_not_follow_you_to_another_tab() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::ClosePane);
    assert_eq!(
        t.notice_text(),
        "a command is still running — press again to close this pane"
    );

    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    assert!(!t.notice(), "the new tab's pane is idle: no warning");

    // Back on the busy pane the count starts over.
    t.act(Action::PrevTab);
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 2, "first press warns again");
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 1);
}

/// A close question and a failure read as warnings; "zoomed" and
/// "opening" are plain facts.
#[test]
fn notices_have_the_tone_of_what_they_say() {
    use flux_renderer::NoticeTone;
    let Some(mut t) = split_app() else { return };
    let tone = |t: &TestApp| {
        t.app
            .notice(std::time::Instant::now())
            .map(|(_, tone)| tone)
    };

    t.act(Action::ZoomPane);
    assert_eq!(tone(&t), Some(NoticeTone::Info));
    t.act(Action::ZoomPane);

    fake_opener(&mut t, || Ok(()));
    t.act(Action::OpenConfig);
    assert_eq!(tone(&t), Some(NoticeTone::Info));
    fake_opener(&mut t, || Err(std::io::Error::other("no opener here")));
    t.act(Action::OpenConfig);
    assert_eq!(tone(&t), Some(NoticeTone::Warning));
    t.app.notices.drop_passing();
    t.app.refresh_notice();

    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::ClosePane);
    assert_eq!(tone(&t), Some(NoticeTone::Warning));
}

/// Notices are centered over the panes, clear of the sidebar, and
/// follow the sidebar when it is hidden.
#[test]
fn notices_keep_clear_of_the_sidebar() {
    let Some(mut t) = TestApp::new() else { return };
    let area = |t: &TestApp| t.app.renderer.as_ref().unwrap().notice_area();
    let sidebar = t.app.sidebar_width_px();
    assert!(sidebar > 0.0);
    assert_eq!(area(&t), (sidebar, 1600.0 - sidebar));

    // A notice already up moves with the sidebar.
    t.app
        .flash_notice("hello".into(), flux_renderer::NoticeTone::Info);
    let left = |t: &TestApp| t.app.renderer.as_ref().unwrap().notice_left().unwrap();
    let with_sidebar = left(&t);
    assert!(with_sidebar > sidebar);

    t.act(Action::ToggleSidebar);
    assert_eq!(area(&t), (0.0, 1600.0));
    assert!(
        (left(&t) - (with_sidebar - sidebar / 2.0)).abs() < 0.5,
        "moved left by half the sidebar's width"
    );
}

/// Zooming the pane, or some other pane's shell exiting, is not
/// "leaving this pane": the warning stays armed for its second press.
#[test]
fn a_pane_close_warning_survives_what_leaves_focus_alone() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    t.act(Action::PrevTab);

    t.act(Action::ClosePane);
    t.act(Action::ZoomPane);
    t.exit(2);
    assert_eq!(t.tabs(), 1, "the other tab's shell exited");
    assert!(t.notice_text().contains("press again to close this pane"));
    t.act(Action::ClosePane);
    assert_eq!(t.panes(), 1, "the second press closed it");
}

/// The input bar shows a cursor only where typing lands in it: not
/// while a program has the keys.
#[test]
fn the_input_bar_has_no_cursor_while_a_program_runs() {
    use super::display::bar_cursor;
    let Some(mut t) = TestApp::new() else { return };
    let cursor = |t: &TestApp, focused| bar_cursor(t.app.mux.focused_pane().unwrap(), focused);
    assert_eq!(cursor(&t, true), Some((0, 0)));
    assert_eq!(cursor(&t, false), None, "never on an unfocused pane");

    assert!(t.app.bar_cursor_drawn);

    // Nothing is pressed between here and the checks: the shell's
    // own output must get the bar redrawn.
    t.feed(0, RUNNING);
    assert_eq!(cursor(&t, true), None);
    assert!(!t.app.bar_cursor_drawn, "the bar was redrawn without it");

    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(cursor(&t, true), Some((0, 0)));
    assert!(t.app.bar_cursor_drawn, "and again with it");
}

// ---- camera ----

impl TestApp {
    /// Draw the app as it stands and save it as `name`.png in `dir`.
    fn shoot(&mut self, dir: &std::path::Path, name: &str) {
        self.app.update_display();
        let path = dir.join(format!("{name}.png"));
        self.app
            .renderer
            .as_mut()
            .unwrap()
            .capture()
            .expect("capture")
            .write_png(&path)
            .expect("write png");
        eprintln!("wrote {}", path.display());
    }
}

/// Not an assertion — a camera. With `FLUX_SNAPSHOT_DIR` set (and a
/// GPU), walks the whole app through its screens and saves each as a
/// PNG there, so they can be looked at. Does nothing otherwise.
#[test]
fn snapshot_app_screens_when_asked() {
    let Some(dir) = std::env::var_os("FLUX_SNAPSHOT_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).expect("create FLUX_SNAPSHOT_DIR");
    let cwd = std::env::temp_dir().join(format!("flux-camera-{}", std::process::id()));
    for name in ["alpha", "albatross"] {
        std::fs::create_dir_all(cwd.join(name)).unwrap();
    }
    std::fs::write(cwd.join("almanac.txt"), "x").unwrap();
    let camera = Camera { dir, cwd };

    camera.tour(PANES_AND_SIDEBAR);
    camera.tour(CARDS_AND_THE_COMMAND_LINE);
    std::fs::remove_dir_all(&camera.cwd).unwrap();
    camera.tour(&[scene_theme_picker]);
    for (name, _) in crate::theme::BUILT_IN {
        camera.shoot_theme(name);
    }
}

/// Where the camera saves its pictures, and a folder of its own with
/// a few names in it for the shells to stand in.
struct Camera {
    dir: std::path::PathBuf,
    cwd: std::path::PathBuf,
}

/// One stop on a tour: gets the app to a screen, saves a picture or
/// a few of it, and tidies up for the scene after it.
type Scene = fn(&mut TestApp, &Camera);

/// One window walked from a single pane to the settings page. Each
/// scene starts from where the one before it left the app.
const PANES_AND_SIDEBAR: &[Scene] = &[
    scene_completion_popup,
    scene_split,
    scene_zoomed,
    scene_close_warning,
    scene_two_tabs,
    scene_rail,
    scene_settings,
];

/// A second window: two tabs, the second with a program that has
/// named its session. Each scene starts from where the one before it
/// left the app.
const CARDS_AND_THE_COMMAND_LINE: &[Scene] = &[
    scene_cards,
    scene_input_color,
    scene_history,
    scene_menu,
    scene_ui_large,
    scene_sweep,
];

impl Camera {
    /// A new app, taken through `scenes` in order.
    fn tour(&self, scenes: &[Scene]) {
        let mut t = TestApp::new().expect("FLUX_SNAPSHOT_DIR is set, so a GPU is required");
        for scene in scenes {
            scene(&mut t, self);
        }
    }

    /// `theme-<name>`: a built-in theme with a little of everything
    /// on screen: output in the sixteen colors, a failed command, a
    /// split, the sidebar with a second tab, and a notice.
    fn shoot_theme(&self, name: &str) {
        let mut t = TestApp::themed(name).expect("a GPU is required");
        t.feed(0, RUNNING);
        t.feed(0, sixteen_colors().as_bytes());
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
        t.feed(0, RUNNING);
        t.feed(0, b"cargo: this one failed\r\n");
        t.feed(0, &finished(1));
        t.feed(0, PROMPT);
        t.type_text("echo typed in the input box");
        t.act(Action::SplitRight);
        t.feed(1, PROMPT);
        t.feed(1, RUNNING);
        t.feed(1, b"a program is running here\r\n");
        t.act(Action::NewTab);
        t.act(Action::PrevTab);
        t.act(Action::ClosePane);
        t.shoot(&self.dir, &format!("theme-{name}"));
        if name == "tokyo-night-neon" {
            scene_neon_overlays(&mut t, self);
        }
    }
}

/// Three lines of shell output: the eight normal colors, the eight
/// bright ones, then plain, bold and reversed text.
fn sixteen_colors() -> String {
    use std::fmt::Write as _;

    let mut colors = String::from("normal ");
    for color in 0..8 {
        write!(colors, "\x1b[3{color}m\u{2588}\u{2588}abc ").expect("a String takes any text");
    }
    colors.push_str("\x1b[0m\r\nbright ");
    for color in 0..8 {
        write!(colors, "\x1b[9{color}m\u{2588}\u{2588}abc ").expect("a String takes any text");
    }
    colors.push_str("\x1b[0m\r\nplain text, \x1b[1mbold\x1b[0m, \x1b[7mreversed\x1b[0m\r\n");
    colors
}

/// `theme-neon-palette`, `theme-neon-settings`: the command palette
/// and the settings page in one theme. The palette's selected row is
/// the one place a theme's "selected" pair is seen whole.
fn scene_neon_overlays(t: &mut TestApp, camera: &Camera) {
    t.act(Action::CommandPalette);
    t.key(NamedKey::ArrowDown);
    t.shoot(&camera.dir, "theme-neon-palette");
    t.key(NamedKey::Escape);
    t.act(Action::OpenSettings);
    t.key(NamedKey::ArrowDown);
    t.shoot(&camera.dir, "theme-neon-settings");
    t.act(Action::ClosePane);
}

/// `app-popup`: one pane with some output and a completion menu open.
fn scene_completion_popup(t: &mut TestApp, camera: &Camera) {
    let osc7 = format!("\x1b]7;file://localhost{}\x1b\\", camera.cwd.display());
    t.feed(0, RUNNING);
    t.feed(0, b"total 3\r\nalbatross  alpha  almanac.txt\r\n");
    t.feed(0, &finished(0));
    t.feed(0, osc7.as_bytes());
    t.feed(0, PROMPT);
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    t.shoot(&camera.dir, "app-popup");
    t.key(NamedKey::Escape);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
}

/// `app-split`: two panes; the right one has a program running.
fn scene_split(t: &mut TestApp, camera: &Camera) {
    t.act(Action::SplitRight);
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    t.feed(1, b"claude is thinking...\r\n");
    t.shoot(&camera.dir, "app-split");
}

/// `app-zoomed`: the focused pane of the split, zoomed.
fn scene_zoomed(t: &mut TestApp, camera: &Camera) {
    t.act(Action::ZoomPane);
    t.shoot(&camera.dir, "app-zoomed");
    t.act(Action::ZoomPane);
}

/// `app-close-warning`: the warning for closing a pane with a
/// program running.
fn scene_close_warning(t: &mut TestApp, camera: &Camera) {
    t.act(Action::ClosePane);
    t.shoot(&camera.dir, "app-close-warning");
}

/// `app-two-tabs`: a second tab, so the sidebar has something to show.
fn scene_two_tabs(t: &mut TestApp, camera: &Camera) {
    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    t.shoot(&camera.dir, "app-two-tabs");
}

/// `app-rail`, `app-rail-opening`, `app-rail-open`: the sidebar as a
/// rail of icons; then opened by the pointer, half way and all the way.
fn scene_rail(t: &mut TestApp, camera: &Camera) {
    t.act(Action::SidebarRail);
    t.shoot(&camera.dir, "app-rail");
    let (_, y) = t.sidebar_entry(1);
    let rail = f64::from(t.app.sidebar_width_px());
    t.move_to(rail * 0.5, y);
    let set_off = std::time::Instant::now();
    t.app.update_sidebar_at(set_off + crate::rail::TRAVEL / 5);
    t.shoot(&camera.dir, "app-rail-opening");
    t.settle_rail();
    t.shoot(&camera.dir, "app-rail-open");
    t.move_to(1200.0, 600.0);
    t.settle_rail();
    t.act(Action::SidebarRail);
}

/// `app-settings`: the settings page, with the keyboard on a row.
/// `app-settings-colors`: its colors section, with a hex code being
/// typed.
fn scene_settings(t: &mut TestApp, camera: &Camera) {
    t.act(Action::OpenSettings);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.shoot(&camera.dir, "app-settings");
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    let (x, y) = t.settings_part(3, flux_renderer::RowPart::Control);
    t.click(x, y);
    for _ in 0..4 {
        t.key(NamedKey::Backspace);
    }
    t.shoot(&camera.dir, "app-settings-colors");
    t.key(NamedKey::Escape);
    t.act(Action::ClosePane);
}

/// `app-card`: the card beside a hovered entry, for a tab whose
/// program has named its session. `app-card-failed`: the card of a
/// tab whose last command failed. `app-card-needs-you`: the program
/// says it has stopped for a permission.
fn scene_cards(t: &mut TestApp, camera: &Camera) {
    t.cd(0, &camera.cwd);
    t.feed(0, b"cargo test --workspace\r\n");
    t.feed(0, RUNNING);
    t.feed(0, &finished(1));
    t.feed(0, PROMPT);
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.cd(1, &camera.cwd);
    t.feed(1, b"claude\r\n");
    t.feed(1, RUNNING);
    TestApp::command_under_way();
    t.feed(1, b"\x1b]2;Flux plan audit and execution\x07");
    let (x, y) = t.sidebar_entry(1);
    t.move_to(x, y);
    t.shoot(&camera.dir, "app-card");
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    t.shoot(&camera.dir, "app-card-failed");
    t.feed(
        1,
        b"\x1b]7501;state=blocked:kind=permission:app=claude-code:msg=UnVuIGNhcmdvIHRlc3Q/\x07",
    );
    let (x, y) = t.sidebar_entry(1);
    t.move_to(x, y);
    t.shoot(&camera.dir, "app-card-needs-you");
}

/// `app-input-color`: the command line, colored as typed: a command
/// the shell can run, a path that is there, a string, and a typo.
fn scene_input_color(t: &mut TestApp, camera: &Camera) {
    t.move_to(1200.0, 400.0);
    t.act(Action::PrevTab);
    t.feed(0, b"\x1b]7770;names;git grep ls cat\x1b\\");
    std::fs::create_dir_all(camera.cwd.join("src")).unwrap();
    t.type_text("cat src -n | gerp \"needs you\" $HOME && ls # tidy");
    t.shoot(&camera.dir, "app-input-color");
}

/// `app-history`: the history panel, a few commands back.
/// `app-history-search`: the same panel as a search.
fn scene_history(t: &mut TestApp, camera: &Camera) {
    for _ in 0..80 {
        t.key(NamedKey::Backspace);
    }
    for (ago, command) in [
        (95 * 86_400, "claude --resume b3a50c65"),
        (15 * 86_400, "cd ~/Downloads/"),
        (86_400, "cd ~/src/flux/"),
        (4 * 3_600, "git pull"),
        (3_600, "cargo run --release"),
    ] {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        t.app
            .pane_mut()
            .unwrap()
            .input
            .history()
            .append_at(command.into(), Some(now - ago));
    }
    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::ArrowUp);
    t.shoot(&camera.dir, "app-history");
    t.key(NamedKey::Escape);
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.type_text("cd");
    t.shoot(&camera.dir, "app-history-search");
    t.key(NamedKey::Escape);
}

/// `app-menu`, `app-menu-file`: the completion menu with its card,
/// on a folder and on a file of this repo.
fn scene_menu(t: &mut TestApp, camera: &Camera) {
    let here = std::env::current_dir().unwrap();
    let repo = here.parent().and_then(|p| p.parent()).unwrap_or(&here);
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", repo.display()).as_bytes(),
    );
    t.type_text("cat ");
    t.key(NamedKey::Tab);
    t.key(NamedKey::ArrowDown);
    t.shoot(&camera.dir, "app-menu");
    t.key(NamedKey::Escape);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.type_text("cat crates/flux-terminal/src/state/");
    t.key(NamedKey::Tab);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.shoot(&camera.dir, "app-menu-file");
    t.key(NamedKey::Escape);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
}

/// `app-ui-large`, `app-ui-large-settings`, `app-ui-large-palette`:
/// the UI's text at 17 points: sidebar, settings, a menu.
fn scene_ui_large(t: &mut TestApp, camera: &Camera) {
    t.app.config.ui.font_size = 17.0;
    t.app.apply_ui_font();
    t.shoot(&camera.dir, "app-ui-large");
    t.act(Action::OpenSettings);
    t.shoot(&camera.dir, "app-ui-large-settings");
    t.act(Action::CommandPalette);
    t.shoot(&camera.dir, "app-ui-large-palette");
    t.key(NamedKey::Escape);
    t.app.close_current_tab();
    t.app.config.ui.font_size = 13.0;
    t.app.apply_ui_font();
}

/// `app-sweep-1` to `-3`: a working tab's bar, part way across; and
/// one that knows how far along it is.
fn scene_sweep(t: &mut TestApp, camera: &Camera) {
    t.feed(0, b"make\r\n");
    t.feed(0, RUNNING);
    t.feed(
        1,
        b"\x1b]7501;state=working:progress=65:app=claude-code\x07",
    );
    let from = t.app.sweep_from;
    for (n, tenths) in [3u32, 5, 7].into_iter().enumerate() {
        t.app
            .update_sidebar_at(from + crate::app::SWEEP_CROSSING * tenths / 10);
        t.shoot(&camera.dir, &format!("app-sweep-{}", n + 1));
    }
}

/// `theme-picker`: the theme picker over a live preview.
fn scene_theme_picker(t: &mut TestApp, camera: &Camera) {
    t.feed(0, RUNNING);
    t.feed(
        0,
        b"\x1b[32mgreen\x1b[0m \x1b[31mred\x1b[0m \x1b[34mblue\x1b[0m plain\r\n",
    );
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    t.act(Action::NewTab);
    t.act(Action::PrevTab);
    t.act(Action::PickTheme);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.shoot(&camera.dir, "theme-picker");
}

// ---- the mouse on an overlay ----

impl TestApp {
    /// The middle of row `index` of the overlay on screen.
    fn overlay_row(&self, index: usize) -> (f64, f64) {
        let (x, y) = self
            .app
            .renderer
            .as_ref()
            .unwrap()
            .overlay_row_center(index)
            .unwrap_or_else(|| panic!("the overlay shows no row {index}"));
        (f64::from(x), f64::from(y))
    }
}

/// A click on a palette row runs that row's action, as Enter on it
/// would, and its release does not land on what was behind.
#[test]
fn a_click_on_a_palette_row_runs_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let wanted = t.app.palette.results()[3];
    assert_ne!(Some(wanted), t.app.palette.picked(), "not the selected row");
    // Something whose effect shows: pick the row that opens a tab.
    t.type_text("new tab");
    assert_eq!(t.app.palette.picked(), Some(Action::NewTab));
    let tabs = t.tabs();
    let (x, y) = t.overlay_row(0);
    t.click(x, y);
    assert!(!t.overlay(), "the click closed the palette");
    assert_eq!(t.tabs(), tabs + 1, "and ran the row's action");
    assert!(!t.app.mouse.swallow_release, "the release was consumed");
}

/// A click picks the row under the pointer, not the selected one.
#[test]
fn a_click_picks_the_row_under_the_pointer_not_the_selected_one() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("tab");
    let results = t.app.palette.results();
    assert!(results.len() >= 3, "several rows match");
    let third = results[2];
    assert_eq!(t.app.palette.selected, 0);
    let (x, y) = t.overlay_row(2);
    t.move_to(x, y);
    assert_eq!(
        t.app.palette.selected, 0,
        "hovering does not move the selection"
    );
    assert!(t.overlay());
    t.mouse_down();
    assert_eq!(t.app.palette.picked(), Some(third));
    assert!(!t.overlay());
}

/// A click on the panel but on no row leaves the overlay open; a
/// click outside the panel closes it.
#[test]
fn a_click_on_the_panel_itself_keeps_it_open() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let (x, row_y) = t.overlay_row(0);
    // Two rows up from the first result: the search line.
    let (_, next_y) = t.overlay_row(1);
    t.click(x, row_y - 2.0 * (next_y - row_y));
    assert!(t.overlay(), "a click on the search line closed the palette");
    let tabs = t.tabs();
    t.click(2.0, f64::from(t.app.screen.height) - 2.0);
    assert!(!t.overlay(), "a click outside did not close it");
    assert_eq!(t.tabs(), tabs);
}

/// A click on a theme in the picker keeps it, as Enter would.
#[test]
fn a_click_on_a_theme_keeps_it() {
    let scratch = Scratch::new("picker-click");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::PickTheme);
    let wanted = t.app.theme_picker.results()[4].name.clone();
    let (x, y) = t.overlay_row(4);
    t.click(x, y);
    assert!(!t.picker_open());
    assert_eq!(t.app.config.theme.name.as_deref(), Some(wanted.as_str()));
    assert!(
        TestApp::config_text(&scratch).contains(&format!("name = \"{wanted}\"")),
        "the choice was written to the config"
    );
}

impl TestApp {
    fn hovered_row(&self) -> Option<usize> {
        self.app.renderer.as_ref().unwrap().overlay_hover()
    }

    fn right_click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.app
            .on_mouse_button(ElementState::Pressed, MouseButton::Right);
        self.app
            .on_mouse_button(ElementState::Released, MouseButton::Right);
    }
}

/// In a list scrolled to its end, a click still picks the row under
/// the pointer: rows on screen are counted from the first one shown.
#[test]
fn a_click_in_a_scrolled_palette_picks_the_row_under_the_pointer() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    let results = t.app.palette.results();
    for _ in 0..10 {
        t.key(NamedKey::PageDown);
    }
    let last = results.len() - 1;
    assert_eq!(t.app.palette.selected, last, "at the end of the list");
    let shown_selected = t.app.renderer.as_ref().unwrap().overlay_selected().unwrap();
    assert!(
        shown_selected < last,
        "the list is scrolled: not all of it fits"
    );
    // The row two above the selected one.
    let wanted = results[last - 2];
    let (x, y) = t.overlay_row(shown_selected - 2);
    t.move_to(x, y);
    t.mouse_down();
    assert_eq!(t.app.palette.picked(), Some(wanted));
}

/// The pointer marks the row it is over, and stops marking it when
/// it moves off the rows or out of the window.
#[test]
fn the_pointer_marks_the_palette_row_it_is_over() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    assert_eq!(t.hovered_row(), None);
    let (x, y) = t.overlay_row(3);
    t.move_to(x, y);
    assert_eq!(t.hovered_row(), Some(3));
    // Typing changes the rows; the pointer has not moved and is
    // still over the fourth, if there is one.
    t.type_text("tab");
    assert_eq!(t.hovered_row(), Some(3));
    t.type_text("zzzz");
    assert_eq!(t.hovered_row(), None, "no rows are left under the pointer");
    t.key(NamedKey::Backspace);
    t.app.palette = crate::palette::Palette::default();
    t.app.refresh_overlay();
    assert_eq!(t.hovered_row(), Some(3));
    t.app.on_cursor_left();
    assert_eq!(t.hovered_row(), None);
}

/// Double-clicking "Change theme" in the palette opens the picker and
/// stops there: the second click does not keep whichever theme the
/// picker put under the pointer. Once the pointer moves, clicks count.
#[test]
fn a_double_click_on_change_theme_does_not_also_pick_a_theme() {
    let scratch = Scratch::new("picker-double-click");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = TestApp::config_text(&scratch);
    t.act(Action::CommandPalette);
    t.type_text("e");
    let row = t
        .app
        .palette
        .results()
        .iter()
        .position(|action| *action == Action::PickTheme)
        .expect("\"e\" matches Change theme");
    let (x, y) = t.overlay_row(row);
    t.click(x, y);
    assert!(t.picker_open(), "the first click opened the picker");
    t.click(x, y);
    assert!(t.picker_open(), "the second click did nothing");
    assert_eq!(TestApp::config_text(&scratch), before);

    // A deliberate click after moving does pick.
    let (x, y) = t.overlay_row(1);
    t.move_to(x + 40.0, y);
    t.click(x + 40.0, y);
    assert!(!t.picker_open());
    assert_ne!(TestApp::config_text(&scratch), before);
}

/// Only the left button picks a row. The others do nothing on the
/// panel, and still close the overlay outside it.
#[test]
fn a_right_click_on_a_palette_row_runs_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::CommandPalette);
    t.type_text("new tab");
    let tabs = t.tabs();
    let (x, y) = t.overlay_row(0);
    t.right_click(x, y);
    assert!(t.overlay(), "the palette is still open");
    assert_eq!(t.tabs(), tabs);
    assert!(!t.app.mouse.swallow_release, "the release was consumed");
    t.right_click(2.0, f64::from(t.app.screen.height) - 2.0);
    assert!(!t.overlay());
}

// ---- the menu bar ----

/// A pick in the menu bar reaches the app through its queue and does
/// what the action's key does.
#[test]
fn a_menu_pick_runs_its_action() {
    let Some(mut t) = TestApp::new() else { return };
    let (send, receive) = std::sync::mpsc::channel();
    t.app.menu_actions = Some(receive);
    send.send(Action::NewTab).unwrap();
    send.send(Action::NewTab).unwrap();
    let tabs = t.tabs();
    t.app.run_menu_picks();
    assert_eq!(t.tabs(), tabs + 2);
    // Nothing waiting: nothing happens.
    t.app.run_menu_picks();
    assert_eq!(t.tabs(), tabs + 2);
}

/// A menu item does what its key does, wherever the key would be
/// swallowed, declined or handed on. With a full-screen program
/// running, with the palette open, and at a plain prompt, a pick
/// leaves the app exactly where the key press leaves it.
#[test]
fn a_menu_pick_does_what_its_key_does() {
    type SetUp = fn(&mut TestApp);
    // (what was set up, what is compared)
    let picks = [
        Action::NewTab,
        Action::Paste,
        Action::Undo,
        // In a tab of one pane these decline, and the arrow goes on
        // to the prompt or the program.
        Action::FocusPaneLeft,
        Action::PrevBlock,
        Action::ScrollPageUp,
        Action::CommandPalette,
        Action::ShowShortcuts,
    ];
    let scenes: [(&str, SetUp); 3] = [
        ("at the prompt", |t| t.type_text("hello")),
        ("under a full-screen program", |t| {
            t.feed(0, RUNNING);
            t.feed(0, b"\x1b[?1049h");
        }),
        ("with the palette open", |t| t.act(Action::CommandPalette)),
    ];
    for (scene, set_up) in scenes {
        for action in picks {
            let state = |by_menu: bool| {
                let mut t = TestApp::new()?;
                set_up(&mut t);
                t.app.last_key_action = None;
                if by_menu {
                    t.app.run_menu_action(action, std::time::Instant::now());
                } else {
                    t.act(action);
                }
                let pane = t.app.mux.focused_pane().unwrap();
                Some((
                    t.tabs(),
                    format!("{:?}", std::mem::discriminant(&t.app.popup)),
                    t.written(0),
                    pane.input.cursor(),
                    t.app.modifiers,
                ))
            };
            let (Some(by_key), Some(by_menu)) = (state(false), state(true)) else {
                return;
            };
            assert_eq!(by_menu, by_key, "{action:?} {scene}: menu pick against key");
        }
    }
}

/// An action with no key still runs from its menu item: an overlay
/// is put away first, and the prompt's own actions wait while a
/// program has the keyboard.
#[test]
fn a_menu_pick_of_an_unbound_action_still_runs() {
    let Some(mut t) = TestApp::new() else { return };
    let unbind: std::collections::HashMap<String, String> =
        [("new_tab".to_string(), String::new())].into();
    t.app.keymap = t.app.keymap.clone().with_overrides(&unbind);
    assert!(t.app.keymap.chord_for(Action::NewTab).is_none());
    let now = std::time::Instant::now;
    let tabs = t.tabs();
    t.app.run_menu_action(Action::NewTab, now());
    assert_eq!(t.tabs(), tabs + 1);

    t.act(Action::CommandPalette);
    t.app.last_menu_action = None;
    t.app.run_menu_action(Action::NewTab, now());
    assert!(!t.overlay(), "the overlay was put away");
    assert_eq!(t.tabs(), tabs + 2);
}

/// A chord that is also a menu item's key runs its action once, even
/// if the system hands Flux both the key and the menu pick. Two
/// presses apart in time are two presses.
#[test]
fn a_chord_delivered_as_key_and_menu_pick_runs_once() {
    use std::time::{Duration, Instant};
    let Some(mut t) = TestApp::new() else { return };
    let tabs = t.tabs();

    // Key first, then the menu pick of the same press.
    t.act(Action::NewTab);
    let (_, pressed) = t.app.last_key_action.expect("the key was noted");
    t.app
        .run_menu_action(Action::NewTab, pressed + Duration::from_millis(5));
    assert_eq!(t.tabs(), tabs + 1, "one press, one tab");
    // Another action at the same moment is its own press.
    t.app
        .run_menu_action(Action::SplitRight, pressed + Duration::from_millis(5));
    assert_eq!(t.app.mux.focused_tab().unwrap().visible_panes().len(), 2);
    // The same item picked later is a second press.
    t.app
        .run_menu_action(Action::NewTab, pressed + Duration::from_millis(400));
    assert_eq!(t.tabs(), tabs + 2);

    // Menu pick first, then the key of the same press: stamped in
    // the future so the key, pressed now, is surely within reach.
    t.app.last_menu_action = Some((Action::NewTab, Instant::now() + Duration::from_secs(5)));
    t.act(Action::NewTab);
    assert_eq!(t.tabs(), tabs + 2, "the key of a press the menu ran");
    // A pick long ago does not eat a key.
    let long_ago = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
    t.app.last_menu_action = Some((Action::NewTab, long_ago));
    t.act(Action::NewTab);
    assert_eq!(t.tabs(), tabs + 3);
}

// ---- the settings page ----

impl TestApp {
    /// The middle of `part` of settings row `row`.
    fn settings_part(&self, row: usize, part: flux_renderer::RowPart) -> (f64, f64) {
        let hit = flux_renderer::PageHit::Row(row, part);
        let (x, y) = self
            .app
            .renderer
            .as_ref()
            .unwrap()
            .page_center_of(hit)
            .unwrap_or_else(|| panic!("{hit:?} is not on the page"));
        (f64::from(x), f64::from(y))
    }

    fn settings_section(&self, index: usize) -> (f64, f64) {
        let (x, y) = self
            .app
            .renderer
            .as_ref()
            .unwrap()
            .page_center_of(flux_renderer::PageHit::Section(index))
            .expect("the section is on the page");
        (f64::from(x), f64::from(y))
    }
}

/// The settings page opens like a tab: listed in the sidebar after
/// the tabs, shown in place of the panes, and closed by the key that
/// closes a tab. The shell under it gets none of the keys.
#[test]
fn settings_open_as_a_tab_of_their_own() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    assert!(!t.app.settings_shown());
    t.act(Action::OpenSettings);
    assert!(t.app.settings_shown());
    let (entries, focused, ..) = t.app.last_sidebar.clone().expect("a sidebar");
    assert_eq!(entries.len(), 3, "two tabs and the settings entry");
    assert_eq!(entries[2].title, "Settings");
    assert_eq!(focused, 2, "the settings entry is the one in front");

    // Typing goes nowhere near a shell.
    t.type_text("rm -rf");
    t.key(NamedKey::Enter);
    assert_eq!((t.written(0), t.written(1)), (String::new(), String::new()));

    clicks_go_to_a_tab_and_back_to_settings(&mut t);
    the_tab_keys_reach_settings(&mut t);
    the_close_key_closes_the_settings_tab(&mut t);
}

/// A click on a tab goes back to it and the settings entry stays; a
/// click on that entry brings the page back.
fn clicks_go_to_a_tab_and_back_to_settings(t: &mut TestApp) {
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(!t.app.settings_shown());
    assert_eq!(t.current_tab(), 0);
    assert_eq!(t.input(), "", "nothing was typed into its prompt");
    assert!(t.app.settings.is_some(), "still in the sidebar");
    // A click on its entry brings it back.
    let (x, y) = t.sidebar_entry(2);
    t.click(x, y);
    assert!(t.app.settings_shown());
}

/// It is a tab like the others: the tab keys reach it.
fn the_tab_keys_reach_settings(t: &mut TestApp) {
    t.act(Action::NextTab);
    assert_eq!(t.current_tab(), 0, "past the last tab, round to the first");
    t.act(Action::PrevTab);
    assert!(t.app.settings_shown(), "and back onto Settings");
}

/// The close key closes the page's tab, and no shell's.
fn the_close_key_closes_the_settings_tab(t: &mut TestApp) {
    t.act(Action::ClosePane);
    assert!(t.app.settings.is_none());
    assert!(!t.app.settings_shown());
    assert_eq!(t.tabs(), 2);
    let (entries, ..) = t.app.last_sidebar.clone().unwrap();
    assert_eq!(entries.len(), 2);
}

/// The settings page is not a shell: it is left out of what is saved
/// for the next launch, and when the last shell goes the window's
/// work is done even with the page still open.
#[test]
fn the_settings_tab_is_not_a_shell() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::OpenSettings);
    let layout = t.app.mux.layout().expect("two shells to save");
    assert_eq!(layout.tabs.len(), 2, "the page is not saved");
    assert_eq!(
        layout.current_tab, 1,
        "the shell before the page is in front"
    );

    // Pane actions have nothing to act on.
    t.act(Action::SplitRight);
    t.act(Action::ZoomPane);
    assert_eq!(t.tabs(), 3);
    assert!(t.app.settings_shown());
    assert!(!t.notice(), "and say nothing: {:?}", t.notice_text());

    // Close both shells: the app is done, page or no page.
    let (x, y) = t.sidebar_close(0);
    t.move_to(x, y);
    t.click(x, y);
    assert!(!t.app.shell_exited);
    let (x, y) = t.sidebar_close(0);
    t.move_to(x, y);
    t.click(x, y);
    assert!(t.app.shell_exited, "no shell is left");
}

/// Escape and the tab keys step back to the panes; a new tab takes
/// the page's place on screen.
#[test]
fn the_settings_page_steps_aside_for_tabs_and_panes() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    t.key(NamedKey::Escape);
    assert!(!t.app.settings_shown() && t.app.settings.is_some());
    t.act(Action::OpenSettings);
    t.act(Action::NewTab);
    assert!(!t.app.settings_shown());
    assert_eq!(t.tabs(), 3, "the shell, Settings, and the new tab");
    t.type_text("ls");
    assert_eq!(t.input(), "ls", "the prompt has the keyboard again");
}

/// A stepper press changes the window at once and one line of the
/// config file, and Flux does not take its own write for an edit.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_setting_changes_the_window_and_one_line_of_the_file() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-size");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let size = t.app.font_size;
    let cols = t.app.mux.focused_pane().unwrap().terminal.cols();
    t.act(Action::OpenSettings);
    // Appearance: text size, font, line height, padding.
    let (x, y) = t.settings_part(0, RowPart::More);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.app.font_size, size + 2.0);
    assert_eq!(t.app.config.font.size, size + 2.0);
    assert_eq!(
        TestApp::config_text(&scratch),
        shipped_config_with(
            &format!("size = {size:.1}"),
            &format!("size = {:.1}", size + 2.0)
        )
    );
    // The next look at the files says nothing: Flux wrote it.
    t.look();
    assert!(!t.notice(), "said: {:?}", t.notice_text());
    assert!(t.app.settings_shown());
    // Back on the shell's tab, its pane is fitted to the new size.
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(
        t.app.mux.focused_pane().unwrap().terminal.cols() < cols,
        "bigger text, fewer columns"
    );
}

/// A toggle on the Sidebar section hides the sidebar now and says so
/// in the file; the keyboard can do everything the mouse can.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn settings_work_from_the_keyboard() {
    let scratch = Scratch::new("settings-keys");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    assert!(t.app.sidebar_visible);
    t.act(Action::OpenSettings);
    t.key(NamedKey::Tab);
    t.key(NamedKey::Tab);
    assert_eq!(t.app.settings.as_ref().unwrap().section, 2, "Sidebar");
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert!(!t.app.sidebar_visible, "Enter flipped the toggle");
    assert!(TestApp::config_text(&scratch).contains("visible = false"));
    // Right means "on" for a toggle; again changes nothing.
    t.key(NamedKey::ArrowRight);
    assert!(t.app.sidebar_visible);
    t.key(NamedKey::ArrowRight);
    assert!(t.app.sidebar_visible);
    assert!(TestApp::config_text(&scratch).contains("visible = true"));

    // Width (past "Icons only"), by the arrow keys.
    let width = t.app.config.sidebar.width;
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowLeft);
    assert_eq!(t.app.config.sidebar.width, width - 10.0);
}

/// Typing a font name: Enter keeps it, Escape drops it, and an empty
/// name is refused with the reason on screen.
#[test]
fn a_typed_setting_is_kept_on_enter_and_dropped_on_escape() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-font");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.config.font.family.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(1, RowPart::Control);
    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.type_text("Monaco");
    assert_eq!(t.app.config.font.family, before, "not until Enter");
    t.key(NamedKey::Escape);
    assert_eq!(t.app.config.font.family, before, "Escape drops it");
    assert!(t.app.settings_shown(), "and only ends the typing");

    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.key(NamedKey::Enter);
    assert_eq!(t.app.config.font.family, before, "an empty name is refused");
    assert!(
        t.notice_text().contains("a font needs a name"),
        "{:?}",
        t.notice_text()
    );

    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.type_text("Monaco");
    t.key(NamedKey::Enter);
    assert_eq!(t.app.config.font.family, "Monaco");
    assert!(TestApp::config_text(&scratch).contains("family = \"Monaco\""));
}

/// The theme row opens the picker over the page, and the section
/// list switches sections.
#[test]
fn the_theme_row_opens_the_picker_and_sections_switch() {
    use flux_renderer::RowPart;
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(2);
    t.click(x, y);
    assert_eq!(t.app.settings.as_ref().unwrap().section, 2);
    // Theme and colors: the theme is its first row.
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    let (x, y) = t.settings_part(0, RowPart::Control);
    t.click(x, y);
    assert!(t.picker_open());
    assert!(t.app.settings_shown(), "the page is still under it");
    t.key(NamedKey::Escape);
    assert!(!t.picker_open() && t.app.settings_shown());
}

/// A config that cannot be written: the change holds for the window
/// and the failure is said.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_setting_that_cannot_be_saved_says_so() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-readonly");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions).unwrap();
    let size = t.app.font_size;
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(0, RowPart::Less);
    t.click(x, y);
    assert_eq!(t.app.font_size, size - 1.0, "changed in the window");
    assert!(
        t.notice_text().contains("could not be written"),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// With the page in front, the prompt's own actions have nothing to
/// act on, however they are asked for: palette, menu or key.
#[test]
fn nothing_reaches_the_prompt_under_the_settings_page() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("hello");
    t.act(Action::OpenSettings);
    // As the palette runs a picked row, and as the menu runs an
    // item with no key.
    for action in [
        Action::Undo,
        Action::Paste,
        Action::ScrollPageUp,
        Action::PrevBlock,
    ] {
        assert!(t.app.run_action(action), "{action:?} was taken by the page");
    }
    t.act(Action::Undo);
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "hello", "the prompt was not touched");
    assert_eq!(t.written(0), "");
}

/// Opening the page puts away what belonged to the pane: the find
/// bar would otherwise sit over it.
#[test]
fn opening_settings_closes_the_find_bar() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::Find);
    assert!(matches!(t.app.popup, PopupState::Search));
    t.act(Action::OpenSettings);
    assert!(matches!(t.app.popup, PopupState::Hidden));
    assert!(t.app.settings_shown());
}

/// The page shows what is on screen, not only what the file says:
/// after Cmd+B the toggle reads off, and after zooming the stepper
/// steps from the size in the window.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn settings_show_and_step_from_what_the_window_has() {
    use flux_renderer::{Control, RowPart};
    let scratch = Scratch::new("settings-live");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let size = t.app.font_size;
    t.act(Action::FontBigger);
    t.act(Action::FontBigger);
    t.act(Action::FontBigger);
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(0, RowPart::More);
    t.click(x, y);
    assert_eq!(t.app.font_size, size + 4.0, "one more than the zoomed size");
    assert_eq!(t.app.config.font.size, size + 4.0);

    t.act(Action::ToggleSidebar);
    assert!(!t.app.sidebar_visible);
    let (x, y) = t.settings_section(2);
    t.click(x, y);
    let shown = t.app.settings_config();
    assert_eq!(
        crate::settings::Setting::SidebarVisible.control(&shown, "", &t.app.theme, None),
        Control::Toggle(false),
        "the toggle shows the sidebar as it is"
    );
    let (x, y) = t.settings_part(0, RowPart::Control);
    t.click(x, y);
    assert!(t.app.sidebar_visible, "one click brings it back");
    assert!(TestApp::config_text(&scratch).contains("visible = true"));
}

/// Whole numbers the file keeps without a decimal point stay so.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_setting_keeps_the_files_way_of_writing_numbers() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-ints");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(3, RowPart::More);
    t.click(x, y);
    let text = TestApp::config_text(&scratch);
    assert!(text.contains("padding_horizontal = 12\n"), "{text}");
    assert!(text.contains("padding_vertical = 12\n"));
    let reread: FluxConfig = toml::from_str(&text).expect("still a config");
    assert_eq!(reread.window.padding_horizontal, 12.0);
}

/// A font that is not installed is refused by name, not saved and
/// quietly swapped for another.
#[test]
fn a_font_that_is_not_installed_is_refused() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-nofont");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.config.font.family.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(1, RowPart::Control);
    t.click(x, y);
    t.type_text("NoSuchFontXyz");
    t.key(NamedKey::Enter);
    assert_eq!(t.app.config.font.family, before);
    assert!(
        t.notice_text().contains("is installed"),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(TestApp::config_text(&scratch), SHIPPED_CONFIG);
}

/// Text being typed is kept when the page is left by a click on a
/// tab, as it is by a click elsewhere on the page.
#[test]
fn typed_text_is_kept_when_the_page_is_left() {
    use flux_renderer::RowPart;
    let Some(mut t) = TestApp::new() else { return };
    let before = t.app.config.font.family.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_part(1, RowPart::Control);
    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.type_text("Monaco");
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert!(!t.app.settings_shown());
    assert_eq!(t.app.config.font.family, "Monaco");
}

/// A save of the file that Flux has not yet looked at is taken in
/// before a setting is written on top of it, not marked as seen.
#[test]
fn a_setting_does_not_hide_an_edit_made_to_the_file_meanwhile() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-race");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::OpenSettings);
    // The user saves a new theme name; Flux has not looked yet.
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-latte\"",
        ),
    )
    .unwrap();
    let (x, y) = t.settings_part(0, RowPart::More);
    t.click(x, y);
    assert_eq!(
        t.app.config.theme.name.as_deref(),
        Some("catppuccin-latte"),
        "the edit was taken in"
    );
    let text = TestApp::config_text(&scratch);
    assert!(
        text.contains("name = \"catppuccin-latte\""),
        "and kept in the file"
    );
    assert!(text.contains("size = 15.0"), "with the setting on top");
}

/// The settings entry in the sidebar has a close button like a
/// tab's, the wheel scrolls the page and not the pane under it, and
/// a click on the page is not also a click on that pane.
#[test]
fn the_settings_entry_closes_and_the_page_keeps_the_mouse() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitRight);
    t.act(Action::OpenSettings);
    let focused = t.app.mux.tabs[0].focus;

    // A press on the page: taken, and its release swallowed.
    let (x, y) = t.settings_section(0);
    t.move_to(x + 400.0, y + 300.0);
    t.mouse_down();
    assert!(
        t.app.mouse.swallow_release,
        "the release will not reach a pane"
    );
    t.mouse_up();
    assert_eq!(t.app.mux.tabs[0].focus, focused, "no pane was clicked");

    // The wheel over the page scrolls it (when its rows do not all
    // fit), and nothing reaches the pane.
    let first = t.app.settings.as_ref().unwrap().first_row;
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -3.0));
    assert!(t.app.settings.as_ref().unwrap().first_row >= first);
    assert_eq!(t.written(0), "");

    // Its close button.
    let (x, y) = t.sidebar_close(1);
    t.move_to(x, y);
    t.mouse_down();
    t.mouse_up();
    assert!(t.app.settings.is_none(), "the page is closed");
    assert_eq!(t.tabs(), 1, "and no tab was");
}

/// Changing a color of a built-in theme makes a copy, switches to
/// it, and says so; the next color goes into the same copy. The
/// window shows the color at once.
#[test]
fn a_color_changed_on_a_built_in_theme_edits_a_copy() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    assert_eq!(
        t.app.config.theme.name.as_deref(),
        Some("tokyo-night-storm")
    );
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    // Theme, background, foreground, …
    let type_over = |t: &mut TestApp, row: usize, hex: &str| {
        let (x, y) = t.settings_part(row, RowPart::Control);
        t.click(x, y);
        for _ in 0..9 {
            t.key(NamedKey::Backspace);
        }
        t.type_text(hex);
        t.key(NamedKey::Enter);
    };
    type_over(&mut t, 2, "#ffffff");
    let white = flux_types::Color::from_hex("#ffffff").unwrap();
    assert_eq!(t.app.theme.foreground, white, "on screen at once");
    assert_eq!(
        t.app.config.theme.name.as_deref(),
        Some("tokyo-night-storm-custom")
    );
    assert!(scratch.dir().join("tokyo-night-storm-custom.toml").exists());
    assert!(
        TestApp::config_text(&scratch).contains("name = \"tokyo-night-storm-custom\""),
        "the config names the copy"
    );
    assert!(
        t.notice_text().contains("now editing a copy"),
        "{:?}",
        t.notice_text()
    );

    // A second color: the same file, no second copy.
    type_over(&mut t, 1, "#000000");
    assert_eq!(t.app.theme.background.to_hex(), "#000000");
    assert_eq!(t.app.theme.foreground, white, "the first change is kept");
    assert!(
        !scratch
            .dir()
            .join("tokyo-night-storm-custom-2.toml")
            .exists()
    );

    // Flux wrote both files itself: the next look takes neither for
    // an edit.
    t.app.notices.drop_passing();
    t.app.refresh_notice();
    t.look();
    assert!(!t.notice(), "said: {:?}", t.notice_text());

    // Not a color: refused, with the reason on screen.
    type_over(&mut t, 1, "tomato");
    assert_eq!(t.app.theme.background.to_hex(), "#000000");
    assert!(
        t.notice_text().contains("hex digits"),
        "{:?}",
        t.notice_text()
    );
}

/// Pressing Enter on a color without changing it changes nothing —
/// also for a worked-out color that falls between two hex codes, and
/// so reads back a hair different from what is on screen.
#[test]
fn a_color_typed_back_as_it_was_makes_no_copy() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color-noop");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    // Mocha works most of its chrome out, off the hex grid.
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with(
            "name = \"tokyo-night-storm\"",
            "name = \"catppuccin-mocha\"",
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(t.app.config.theme.name.as_deref(), Some("catppuccin-mocha"));
    let files = |scratch: &Scratch| std::fs::read_dir(scratch.dir()).unwrap().count();
    let before = files(&scratch);
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    // Every row on screen: focus its field, then Enter.
    for row in 1..6 {
        let (x, y) = t.settings_part(row, RowPart::Control);
        t.click(x, y);
        t.key(NamedKey::Enter);
    }
    // And far down the list, among the worked-out chrome colors.
    for _ in 0..30 {
        t.key(NamedKey::ArrowDown);
        t.key(NamedKey::Enter);
        t.key(NamedKey::Enter);
    }
    assert_eq!(t.app.config.theme.name.as_deref(), Some("catppuccin-mocha"));
    assert_eq!(files(&scratch), before, "no theme file was made");
}

/// The copy made for a built-in theme is followed like any theme
/// file: a save of it by hand shows in the window.
#[test]
fn the_copy_of_a_built_in_theme_is_followed_for_edits() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color-watch");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    let (x, y) = t.settings_part(2, RowPart::Control);
    t.click(x, y);
    for _ in 0..9 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("#ffffff");
    t.key(NamedKey::Enter);
    let copy = scratch.dir().join("tokyo-night-storm-custom.toml");
    let text = std::fs::read_to_string(&copy).unwrap();
    assert!(text.contains("#ffffff"));
    std::fs::write(&copy, text.replace("#ffffff", "#00ff00")).unwrap();
    t.look();
    assert_eq!(t.app.theme.foreground.to_hex(), "#00ff00");
}

/// If the config cannot be written, a copy of a built-in theme would
/// be forgotten and made again at every edit: it is undone instead,
/// and the failure said.
#[test]
fn a_copy_is_undone_when_the_config_cannot_name_it() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-color-readonly");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let mut permissions = std::fs::metadata(&file).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions).unwrap();
    let before = t.app.theme.clone();
    t.act(Action::OpenSettings);
    let (x, y) = t.settings_section(1);
    t.click(x, y);
    let (x, y) = t.settings_part(2, RowPart::Control);
    t.click(x, y);
    for _ in 0..9 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("#ffffff");
    t.key(NamedKey::Enter);
    assert_eq!(
        t.app.config.theme.name.as_deref(),
        Some("tokyo-night-storm")
    );
    assert_eq!(t.app.theme, before);
    assert!(!scratch.dir().join("tokyo-night-storm-custom.toml").exists());
    assert!(
        t.notice_text().starts_with("color not changed"),
        "{:?}",
        t.notice_text()
    );
}

/// The bright-bold switch in settings changes what is on screen at
/// once, and says so in the config.
#[test]
fn bright_bold_can_be_switched_off_in_settings() {
    use flux_renderer::RowPart;
    let scratch = Scratch::new("settings-bold");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    assert!(t.app.theme.bold_is_bright);
    // Bold cyan, as `ls` prints a folder.
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[1;36mfolder\x1b[0m\r\n");
    let bright = t.app.theme.ansi(14);
    let plain = t.app.theme.ansi(6);
    let shown = |t: &mut TestApp| {
        t.app.mux.tabs[0]
            .focused_pane_mut()
            .unwrap()
            .terminal
            .grid_snapshot()
            .cells
            .iter()
            .find(|cell| cell.character == 'f')
            .map(|cell| cell.fg)
            .expect("the folder's name is on screen")
    };
    assert_eq!(shown(&mut t), bright);

    t.act(Action::OpenSettings);
    // Appearance: text size, font, line height, padding, bright bold.
    let (x, y) = t.settings_part(4, RowPart::Control);
    t.click(x, y);
    assert!(!t.app.theme.bold_is_bright);
    assert_eq!(shown(&mut t), plain, "old output too, at once");
    assert!(TestApp::config_text(&scratch).contains("bold_is_bright = false"));
}

/// A theme previewed in the picker is colors only: bright bold, when
/// the config has it off, stays off while themes are tried.
#[test]
fn a_previewed_theme_keeps_the_bright_bold_setting() {
    let scratch = Scratch::new("picker-bold");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    std::fs::write(
        scratch.dir().join("config.toml"),
        shipped_config_with("bold_is_bright = true", "bold_is_bright = false"),
    )
    .unwrap();
    t.look();
    assert!(!t.app.theme.bold_is_bright);
    t.act(Action::PickTheme);
    for _ in 0..3 {
        t.key(NamedKey::ArrowDown);
        assert!(!t.app.theme.bold_is_bright, "while previewing");
    }
    t.key(NamedKey::Enter);
    assert!(!t.app.theme.bold_is_bright, "and after keeping one");
}

/// Escape on the settings page goes back to the tab it was opened
/// from, and that is the tab a saved session calls current.
#[test]
fn escape_on_settings_goes_back_where_it_was_opened_from() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::NewTab);
    t.act(Action::Tab1);
    assert_eq!(t.current_tab(), 0);
    t.act(Action::OpenSettings);
    assert_eq!(
        t.app.mux.layout().unwrap().current_tab,
        0,
        "saved now, the first tab comes back in front"
    );
    t.key(NamedKey::Escape);
    assert_eq!(
        t.current_tab(),
        0,
        "not the tab that stands before the page"
    );
}

/// A new tab opened from the settings page starts in the folder of
/// the shell the page was opened from, and text being typed into the
/// page is kept first.
#[test]
fn a_new_tab_from_settings_takes_the_shells_folder() {
    use flux_renderer::RowPart;
    let Some(mut t) = TestApp::new() else { return };
    let folder = std::env::temp_dir();
    t.cd(0, &folder);
    t.act(Action::OpenSettings);
    let before = t.app.config.font.family.clone();
    let (x, y) = t.settings_part(1, RowPart::Control);
    t.click(x, y);
    for _ in 0..before.chars().count() {
        t.key(NamedKey::Backspace);
    }
    t.type_text("Monaco");
    t.act(Action::NewTab);
    assert_eq!(t.app.config.font.family, "Monaco", "the typing was kept");
    assert!(t.app.settings.as_ref().unwrap().typing.is_none());
    assert_eq!(t.started_in(1).as_deref(), Some(folder.as_path()));
}

/// Closing the shell tab in front never lands on the settings page.
#[test]
fn closing_a_shell_tab_does_not_bring_settings_forward() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::OpenSettings);
    t.act(Action::Tab2);
    assert_eq!(t.current_tab(), 1);
    t.act(Action::CloseTab);
    assert_eq!(t.current_tab(), 0);
    assert!(!t.app.settings_shown());
    assert!(t.app.settings.is_some(), "its tab is still there");
}

/// Coming onto the settings page by the tab keys puts a completion
/// menu away, as opening it by its own key does.
#[test]
fn arriving_on_settings_by_any_road_puts_the_menu_away() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    t.key(NamedKey::Escape);
    t.type_text("cd ");
    t.key(NamedKey::Tab);
    if !matches!(t.app.popup, PopupState::Autocomplete) {
        // Nothing to complete in this folder: nothing to check.
        return;
    }
    t.act(Action::NextTab);
    assert!(t.app.settings_shown());
    assert!(matches!(t.app.popup, PopupState::Hidden));
}

// ---- the sidebar as a rail ----

impl TestApp {
    /// Let the rail finish opening or closing: the clock has run
    /// past its travel time, and the timers have had their look.
    fn settle_rail(&mut self) {
        self.app.clock_ahead += crate::rail::TRAVEL * 2;
        let later = self.app.now();
        self.app.run_timers(later);
        self.app.run_timers(later);
    }
}

/// The rail key makes the sidebar a rail of icons: the panes take
/// the room it gives up, and the same key brings the full panel back.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_sidebar_becomes_a_rail_and_the_panes_take_the_room() {
    let Some(mut t) = TestApp::new() else { return };
    let cols = t.app.mux.focused_pane().unwrap().terminal.cols();
    let full = t.app.sidebar_width_px();
    t.act(Action::SidebarRail);
    assert!(t.app.sidebar_rail && t.app.sidebar_visible);
    let rail = t.app.sidebar_width_px();
    assert!(
        rail > 0.0 && rail < full / 2.0,
        "a rail {rail}px wide, full is {full}"
    );
    assert!(
        t.app.mux.focused_pane().unwrap().terminal.cols() > cols,
        "the pane is wider"
    );
    t.act(Action::SidebarRail);
    assert!(!t.app.sidebar_rail);
    assert_eq!(t.app.sidebar_width_px(), full);
    assert_eq!(t.app.mux.focused_pane().unwrap().terminal.cols(), cols);

    // From hidden, the rail key shows it, as a rail.
    t.act(Action::ToggleSidebar);
    assert!(!t.app.sidebar_visible);
    t.act(Action::SidebarRail);
    assert!(t.app.sidebar_visible && t.app.sidebar_rail);
}

/// With the pointer on the rail it opens over the panes — which do
/// not move or resize — and its entries can be clicked at their full
/// width. When the pointer leaves, it closes.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_rail_opens_under_the_pointer_and_closes_when_it_leaves() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::SidebarRail);
    let rail = t.app.sidebar_width_px();
    let full = t.app.config.sidebar.width * t.app.screen.scale;
    let cols = t.app.mux.focused_pane().unwrap().terminal.cols();
    let now = std::time::Instant::now;
    assert_eq!(t.app.sidebar_drawn_px(now()), rail);

    // Onto the rail.
    let (_, y) = t.sidebar_entry(0);
    t.move_to(f64::from(rail) * 0.5, y);
    assert!(t.app.rail.opening());
    assert!(
        t.app
            .run_timers(now())
            .is_some_and(|next| next <= now() + crate::rail::FRAME * 2),
        "the loop is asked back for the next frame"
    );
    t.settle_rail();
    assert_eq!(
        t.app.sidebar_drawn_px(now() + crate::rail::TRAVEL * 2),
        full
    );
    assert_eq!(
        t.app.sidebar_width_px(),
        rail,
        "the panes keep the rail's room"
    );
    assert_eq!(t.app.mux.focused_pane().unwrap().terminal.cols(), cols);
    let (.., labels, floating) = t.app.last_sidebar.clone().unwrap();
    assert_eq!(
        (labels, floating),
        (1000, true),
        "fully open, over the panes"
    );

    // A click far out on the open panel, over where the pane is,
    // goes to the tab and not to the pane.
    assert_eq!(t.current_tab(), 1);
    t.click(f64::from(full) - 60.0, y);
    assert_eq!(t.current_tab(), 0, "the click chose the tab");

    // Off the panel: it closes.
    t.move_to(f64::from(full) + 200.0, y);
    assert!(!t.app.rail.opening());
    t.settle_rail();
    let (.., labels, floating) = t.app.last_sidebar.clone().unwrap();
    assert_eq!((labels, floating), (0, false), "closed again");
}

/// With motion off the rail is open or closed at once, and no frames
/// are asked for.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_rail_jumps_when_motion_is_off() {
    let Some(mut t) = TestApp::bare_with(|config| {
        config.sidebar.rail = true;
        config.sidebar.animate = false;
    }) else {
        return;
    };
    assert!(
        t.app.sidebar_rail,
        "the config's rail is the starting state"
    );
    let rail = t.app.sidebar_width_px();
    let (_, y) = t.sidebar_entry(0);
    t.move_to(f64::from(rail) * 0.5, y);
    let now = std::time::Instant::now();
    assert_eq!(
        t.app.sidebar_drawn_px(now),
        t.app.config.sidebar.width * t.app.screen.scale
    );
    assert!(!t.app.rail.moving(now));
}

impl TestApp {
    /// Wait until a title counts as the running program's own, not
    /// the shell's word that a command has started.
    fn command_under_way() {
        std::thread::sleep(flux_mux::TITLE_SETTLE + std::time::Duration::from_millis(15));
    }

    /// Make the sidebar a rail and open it with the pointer on entry
    /// 0. Returns the rail's width, the full width, and the entry's y.
    #[expect(
        clippy::float_cmp,
        reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
    )]
    fn open_rail(&mut self) -> (f64, f64, f64) {
        self.act(Action::SidebarRail);
        let rail = f64::from(self.app.sidebar_width_px());
        let full = f64::from(self.app.config.sidebar.width * self.app.screen.scale);
        let (_, y) = self.sidebar_entry(0);
        self.move_to(rail * 0.5, y);
        self.settle_rail();
        assert_eq!(f64::from(self.app.sidebar_drawn_px(self.app.now())), full);
        (rail, full, y)
    }
}

/// An open rail lies over the pane. A full-screen program there that
/// asked for the mouse hears nothing of what the pointer does on the
/// panel: not its moves, not the wheel, not a click on the blank
/// below the entries.
#[test]
fn an_open_rail_keeps_the_mouse_from_the_program_under_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1003h\x1b[?1006h");
    let (_, full, y) = t.open_rail();
    let blank = f64::from(t.app.screen.height) - 40.0;
    let sent = t.written(0);

    // Out where the pane is, on an entry and on the blank below.
    t.move_to(full - 60.0, y);
    t.move_to(full - 80.0, blank);
    assert_eq!(t.written(0), sent, "the program was told of a move");
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -3.0));
    assert_eq!(t.written(0), sent, "the program was sent the wheel");
    t.click(full - 80.0, blank);
    assert_eq!(t.written(0), sent, "the program was sent a click");
    assert!(t.app.rail.opening(), "the panel stays open");

    // Off the panel the program hears the pointer again.
    t.move_to(full + 120.0, blank - 200.0);
    assert_ne!(t.written(0), sent);
}

/// At the prompt, a press on the blank of an open rail is not a
/// press on the pane under it: no selection starts there.
#[test]
fn a_press_on_the_blank_of_an_open_rail_is_not_a_press_on_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let (_, full, _) = t.open_rail();
    let blank = f64::from(t.app.screen.height) - 40.0;
    t.move_to(full - 80.0, blank);
    t.mouse_down();
    assert!(!t.app.mouse.dragging(), "a selection began under the panel");
    t.move_to(full - 40.0, blank - 60.0);
    t.mouse_up();
    assert!(
        t.app
            .mux
            .focused_pane()
            .unwrap()
            .terminal
            .selection_text()
            .is_none_or(|text| text.is_empty())
    );
}

/// The settings page is under an open rail too: a click on an entry,
/// out past the rail's own width, chooses the tab.
#[test]
fn an_open_rail_takes_clicks_over_the_settings_page() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    assert_eq!(t.current_tab(), 1);
    let (_, full, y) = t.open_rail();
    t.move_to(full - 60.0, y);
    assert_eq!(t.app.sidebar_hover, Some(0), "the entry is hovered");
    t.click(full - 60.0, y);
    assert_eq!(t.current_tab(), 0, "the click chose the tab");
}

/// A drag begun in a pane that passes over the rail does not open
/// it.
#[test]
fn a_drag_from_a_pane_does_not_open_the_rail() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(rail * 0.5, y);
    assert!(!t.app.rail.opening(), "the drag opened the rail");
    t.mouse_up();
}

/// A drag a program was sent, let go over the rail: the program gets
/// the release it is owed, the drag is over, and the rail opens.
#[test]
fn a_forwarded_drag_let_go_on_the_rail_ends_and_opens_it() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1002h\x1b[?1006h");
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(rail * 0.5, y);
    assert!(!t.app.rail.opening());
    t.mouse_up();
    let sent = t.written(0);
    assert!(sent.ends_with('m'), "no release: {sent:?}");
    assert!(!t.app.mouse.dragging());
    assert!(t.app.rail.opening(), "the pointer is resting on the rail");

    // A release on the panel with no press behind it goes nowhere.
    t.settle_rail();
    t.mouse_up();
    assert_eq!(t.written(0), sent);
}

/// A pointer that outruns the opening — already out where the close
/// button will be — is on the panel, and does not close it.
#[test]
fn a_pointer_ahead_of_the_opening_rail_keeps_it_open() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let full = f64::from(t.app.config.sidebar.width * t.app.screen.scale);
    let (_, y) = t.sidebar_entry(0);
    t.move_to(rail * 0.5, y);
    assert!(f64::from(t.app.sidebar_drawn_px(t.app.now())) < full - 40.0);
    t.move_to(full - 30.0, y);
    assert!(t.app.rail.opening());
    assert_eq!(t.app.sidebar_hover, Some(0));

    // On the way closed it has only what is drawn.
    t.settle_rail();
    t.move_to(full + 200.0, y);
    t.app.clock_ahead += crate::rail::TRAVEL / 2;
    t.move_to(full - 30.0, y);
    assert!(
        !t.app.rail.opening(),
        "a closing rail was caught by its far edge"
    );
}

/// The full panel covers nothing: the wheel over it scrolls the pane
/// as it always did. Over a rail it does not.
#[test]
fn the_wheel_over_the_full_sidebar_still_scrolls_the_pane() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let (x, y) = t.sidebar_entry(0);
    let offset = |t: &TestApp| t.app.mux.focused_pane().unwrap().terminal.display_offset();
    t.move_to(x, y);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 3.0));
    assert!(offset(&t) > 0, "the pane did not scroll");
    let scrolled = offset(&t);
    t.act(Action::SidebarRail);
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    t.app
        .on_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 3.0));
    assert_eq!(offset(&t), scrolled);
}

/// Hidden while open and shown again with the pointer elsewhere, the
/// rail comes back closed.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_rail_hidden_while_open_comes_back_closed() {
    let Some(mut t) = TestApp::new() else { return };
    let (rail, ..) = t.open_rail();
    t.act(Action::ToggleSidebar);
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    t.act(Action::ToggleSidebar);
    assert!(!t.app.rail.opening());
    assert_eq!(f64::from(t.app.sidebar_drawn_px(t.app.now())), rail);
}

/// An overlay takes the pointer: opening one closes the rail, and
/// closing it opens the rail again if the pointer is still there.
/// The pointer leaving the window closes it as well.
#[test]
fn an_overlay_or_the_pointer_leaving_closes_the_rail() {
    let Some(mut t) = TestApp::new() else { return };
    t.open_rail();
    t.act(Action::ShowShortcuts);
    assert!(!t.app.rail.opening(), "open under an overlay");
    t.act(Action::ShowShortcuts);
    assert!(!t.overlay());
    assert!(t.app.rail.opening(), "the pointer is still on it");
    t.settle_rail();
    t.app.on_cursor_left();
    assert!(!t.app.rail.opening(), "the pointer has left the window");
}

/// The close button is drawn only on a fully open panel, and only
/// then does a click land on it: on the way open, the same spot is
/// the entry.
#[test]
fn the_close_button_is_there_only_when_the_rail_is_fully_open() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::NewTab);
    t.act(Action::SidebarRail);
    let rail = f64::from(t.app.sidebar_width_px());
    let (_, y) = t.sidebar_entry(0);
    t.move_to(rail * 0.5, y);
    let button_at = |t: &TestApp| {
        let rect = t.app.renderer.as_ref().unwrap().sidebar_close_rect(
            0,
            t.app.sidebar_drawn_px(t.app.now()),
            t.app.titlebar_height_px(),
        );
        (
            f64::from(rect.x + rect.width * 0.5),
            f64::from(rect.y + rect.height * 0.5),
        )
    };

    // A fifth of the way through its travel.
    t.app.clock_ahead += crate::rail::TRAVEL / 5;
    let (x, y) = button_at(&t);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar_hover, Some(0));
    assert_eq!(t.app.tab_close_at_pixel(x, y), None, "a button not drawn");

    t.settle_rail();
    let (x, y) = button_at(&t);
    t.move_to(x, y);
    assert_eq!(t.app.tab_close_at_pixel(x, y), Some(0));
    t.mouse_down();
    t.mouse_up();
    assert_eq!(t.tabs(), 1, "the click closed the tab");
}

/// A running program's own title is the entry's top line, with the
/// folder moved to the second; at the prompt the folder has the top
/// line again, whatever title was left behind.
#[test]
fn a_running_programs_title_leads_its_entry() {
    let Some(mut t) = TestApp::new() else { return };
    let folder = std::env::temp_dir().join(format!("flux-card-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    t.cd(0, &folder);
    let entry = |t: &TestApp| t.app.last_sidebar.clone().unwrap().0[0].clone();
    t.feed(0, b"\x1b]2;me@mac:~\x07");
    assert_eq!(entry(&t).title, name, "a shell's own title is not shown");

    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    assert_eq!(entry(&t).title, name, "no title yet");
    // The shell's own word that a command began (fish, oh-my-zsh).
    t.feed(0, b"\x1b]2;claude\x07");
    assert_eq!(
        entry(&t).title,
        name,
        "the shell's title is not the program's"
    );
    TestApp::command_under_way();
    t.feed(0, b"\x1b]2;  Plan audit  \x07");
    assert_eq!(entry(&t).title, "Plan audit");
    assert_eq!(entry(&t).subtitle, name, "the folder moves down");

    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(entry(&t).title, name, "a title left behind is not shown");
    t.feed(0, b"sleep 9\r\n");
    t.feed(0, RUNNING);
    assert_eq!(entry(&t).title, name, "nor for the next command");

    // A second start mark is not a new command: the title stands.
    TestApp::command_under_way();
    t.feed(0, b"\x1b]2;Napping\x07");
    assert_eq!(entry(&t).title, "Napping");
    t.feed(0, RUNNING);
    assert_eq!(entry(&t).title, "Napping");
    // The program takes its title back.
    t.feed(0, b"\x1b]2;\x07");
    assert_eq!(entry(&t).title, name);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Hovering an entry puts a card beside the panel: the state, the
/// title, the folder in full, the last command and how it went, and
/// what is in front. It goes when the pointer does, and an overlay
/// takes it down.
#[test]
fn a_hovered_entry_shows_its_card() {
    let Some(mut t) = TestApp::new() else { return };
    let folder = std::env::temp_dir().join(format!("flux-card2-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    t.cd(0, &folder);
    assert!(t.app.last_card.is_none(), "no card with nothing hovered");

    the_card_stands_beside_the_hovered_entry(&mut t, &folder);
    the_card_says_how_the_command_is_going(&mut t);
    an_overlay_takes_the_card_down_and_so_does_the_pointer_leaving(&mut t);
    the_card_is_level_with_its_entry_and_goes_with_the_sidebar(&mut t);
    the_card_is_drawn_again_once_the_sidebar_is_forgotten(&mut t);
    the_settings_tab_has_no_card(&mut t);
    std::fs::remove_dir_all(&folder).unwrap();
}

/// The lines of the card on show.
fn card_lines(t: &TestApp) -> Vec<String> {
    let (card, ..) = t.app.last_card.clone().expect("a card");
    card.lines.into_iter().map(|line| line.text).collect()
}

/// Hovering the first entry: a card beside the panel and near the
/// pointer, with the folder in full and what is in front.
fn the_card_stands_beside_the_hovered_entry(t: &mut TestApp, folder: &std::path::Path) {
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    let (card, left, top) = t.app.last_card.clone().expect("a card");
    assert_eq!(card.state, None, "nothing going on");
    assert_eq!(
        left,
        num::u32_from_f32(t.app.sidebar_width_px()),
        "beside the panel"
    );
    assert!(f64::from(top) < y && y < f64::from(top) + 200.0);
    assert_eq!(
        card_lines(t),
        [folder.display().to_string(), "Shell".to_string()],
        "the folder in full, and what is in front"
    );
    let drawn = t
        .app
        .renderer
        .as_ref()
        .unwrap()
        .sidebar_card_rect()
        .unwrap();
    assert!(drawn.x >= num::f32_from_u32(left) && drawn.width > 0.0);
}

/// A command runs and its program names the session; then it fails.
/// The card says each as it happens.
fn the_card_says_how_the_command_is_going(t: &mut TestApp) {
    t.feed(0, b"cargo build --release\r\n");
    t.feed(0, RUNNING);
    TestApp::command_under_way();
    t.feed(0, b"\x1b]2;Building\x07");
    let (card, ..) = t.app.last_card.clone().unwrap();
    assert_eq!(
        card.state.map(|(_, words)| words).as_deref(),
        Some("Working")
    );
    let lines = card_lines(t);
    assert_eq!(lines[0], "Building");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("cargo build --release · running")),
        "{lines:?}"
    );

    // It fails.
    t.feed(0, &finished(3));
    t.feed(0, PROMPT);
    let lines = card_lines(t);
    assert!(!lines.contains(&"Building".to_string()), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("cargo build --release · failed (3) · ")),
        "{lines:?}"
    );
}

/// An overlay takes the card down; so does the pointer leaving.
fn an_overlay_takes_the_card_down_and_so_does_the_pointer_leaving(t: &mut TestApp) {
    t.act(Action::ShowShortcuts);
    assert!(t.app.last_card.is_none());
    assert!(
        t.app
            .renderer
            .as_ref()
            .unwrap()
            .sidebar_card_rect()
            .is_none()
    );
    t.act(Action::ShowShortcuts);
    assert!(t.app.last_card.is_some(), "the pointer is still there");
    let (x, y) = t.in_pane();
    t.move_to(x, y);
    assert!(t.app.last_card.is_none());
}

/// The card is level with its entry, and goes with the sidebar.
fn the_card_is_level_with_its_entry_and_goes_with_the_sidebar(t: &mut TestApp) {
    t.act(Action::NewTab);
    let entry_h = t.app.renderer.as_ref().unwrap().sidebar_entry_height();
    let (x, y0) = t.sidebar_entry(0);
    t.move_to(x, y0);
    let (_, _, top0) = t.app.last_card.clone().unwrap();
    let (x, y1) = t.sidebar_entry(1);
    t.move_to(x, y1);
    let (_, _, top1) = t.app.last_card.clone().unwrap();
    assert_eq!(top1 - top0, num::u32_from_f32(entry_h));
    t.act(Action::ToggleSidebar);
    assert!(t.app.last_card.is_none(), "a card for a hidden sidebar");
    assert!(
        t.app
            .renderer
            .as_ref()
            .unwrap()
            .sidebar_card_rect()
            .is_none()
    );
    t.act(Action::ToggleSidebar);
    t.act(Action::CloseTab);
}

/// New colors or a new text size: the card is drawn again.
fn the_card_is_drawn_again_once_the_sidebar_is_forgotten(t: &mut TestApp) {
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    assert!(t.app.last_card.is_some());
    t.app.forget_sidebar();
    assert!(t.app.last_card.is_none());
    t.app.update_sidebar();
    assert!(t.app.last_card.is_some());
}

/// The settings tab has no card.
fn the_settings_tab_has_no_card(t: &mut TestApp) {
    t.act(Action::OpenSettings);
    let (x, y) = t.sidebar_entry(1);
    t.move_to(x, y);
    assert_eq!(t.app.sidebar_hover, Some(1));
    assert!(t.app.last_card.is_none());
}

/// A program that asks whether Flux listens for its status (OSC 7501)
/// is told yes, once, and from then on its own word is the tab's
/// status: working, then stopped for the person — which outranks
/// everything — with the reason and its own line on the card.
#[test]
fn a_program_that_reports_its_status_is_taken_at_its_word() {
    let Some(mut t) = TestApp::new() else { return };
    let entry = |t: &TestApp| t.app.last_sidebar.clone().unwrap().0[0].clone();
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    assert_eq!(t.written(0), "", "nothing is said unasked");
    t.feed(0, b"\x1b]7501;?\x07");
    assert_eq!(t.written(0), flux_terminal::status::ANSWER);

    // Idle at its own prompt: no dot, though it is running and quiet.
    t.feed(0, b"\x1b]7501;state=idle:app=claude-code\x07");
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::Idle);
    t.feed(0, b"\x1b]7501;state=working:title=UGxhbiBhdWRpdA==\x07");
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::Running);
    assert_eq!(entry(&t).title, "Plan audit", "the label it reports");

    // "Run cargo test?" in base64.
    t.feed(
        0,
        b"\x1b]7501;state=blocked:kind=permission:app=claude-code:msg=UnVuIGNhcmdvIHRlc3Q/\x1b\\",
    );
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::NeedsYou);
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    let (card, ..) = t.app.last_card.clone().expect("a card");
    assert_eq!(
        card.state.map(|(_, words)| words).as_deref(),
        Some("Needs you: permission")
    );
    let lines: Vec<String> = card.lines.into_iter().map(|line| line.text).collect();
    assert!(
        lines.contains(&"“Run cargo test?”".to_string()),
        "the program's line, in quotes: {lines:?}"
    );
    assert_eq!(
        lines.last().map(String::as_str),
        Some("claude-code"),
        "named by its own word when the process gives no name"
    );
    assert_eq!(
        t.written(0),
        flux_terminal::status::ANSWER,
        "one answer only"
    );

    // Back at the shell's prompt, nothing it said stands.
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert_eq!(entry(&t).status, flux_renderer::TabStatus::Idle);
}

/// An agent that finishes its turn in a background tab is noted like
/// a command that finished there; in the tab on screen it is not.
#[test]
fn a_turn_finished_in_a_background_tab_is_noted() {
    let Some(mut t) = TestApp::new() else { return };
    let status = |t: &TestApp, tab: usize| t.app.last_sidebar.clone().unwrap().0[tab].status;
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b]7501;state=working\x07");
    t.feed(0, b"\x1b]7501;state=done\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Idle, "watched");

    t.feed(0, b"\x1b]7501;state=working\x07");
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Running);
    t.feed(0, b"\x1b]7501;state=done\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Finished);
    t.feed(0, b"\x1b]7501;state=working\x07");
    t.feed(0, b"\x1b]7501;state=error\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Failed);
    // A program that needs you outranks even that.
    t.feed(0, b"\x1b]7501;state=blocked:kind=question\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::NeedsYou);
    // Going idle from idle, or finishing with nothing begun, is not
    // news.
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(0, b"\x1b]7501;state=idle\x07");
    t.feed(0, b"\x1b]7501;state=done\x07");
    assert_eq!(status(&t, 0), flux_renderer::TabStatus::Idle);
}

/// Without shell marks Flux cannot tell a running program from the
/// prompt, and a report is not taken for a running program's.
#[test]
fn a_status_report_with_no_command_running_moves_no_dot() {
    let Some(mut t) = TestApp::new() else { return };
    let status = |t: &TestApp| t.app.last_sidebar.clone().unwrap().0[0].status;
    t.feed(0, b"\x1b]7501;state=blocked:kind=question\x07");
    assert_eq!(status(&t), flux_renderer::TabStatus::Idle);
}

/// The command line is colored as it is typed, from what the shell
/// says it can run: a known command in the theme's green, an unknown
/// one in its red, a string in yellow. The setting turns it off.
#[test]
fn the_command_line_is_colored_as_it_is_typed() {
    let Some(mut t) = TestApp::new() else { return };
    let color_of = |t: &TestApp, at: usize| {
        t.app
            .input_paint
            .iter()
            .find(|paint| paint.start <= at && at < paint.end)
            .and_then(|paint| paint.color)
            .and_then(|color| t.app.theme.ansi.iter().position(|ansi| *ansi == color))
    };
    // The shell has said nothing yet: no command is called missing.
    t.type_text("gerp");
    assert!(t.app.input_paint.is_empty(), "{:?}", t.app.input_paint);

    t.feed(0, b"\x1b]7770;names;git grep ls\x1b\\");
    t.type_text(" ");
    assert_eq!(color_of(&t, 0), Some(1), "not a command: red");
    for _ in 0..5 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("git commit -m 'x'");
    assert_eq!(color_of(&t, 0), Some(2), "a command: green");
    assert_eq!(color_of(&t, 4), None, "an argument: plain");
    assert_eq!(color_of(&t, 11), Some(6), "an option");
    assert_eq!(color_of(&t, 14), Some(3), "a string");

    // The shell says anew what it can run: what is already typed is
    // painted by it at once, with no key pressed.
    t.feed(0, b"\x1b]7770;names;grep ls\x1b\\");
    assert_eq!(color_of(&t, 0), Some(1), "git is gone");

    // Only the box being typed in is painted.
    t.act(Action::SplitRight);
    assert!(t.app.input_paint.is_empty(), "the new pane's box is empty");
    t.act(Action::ClosePane);

    // Off in the config: plain again, at once.
    t.app.config.input.color = false;
    t.app.update_input_display();
    assert!(t.app.input_paint.is_empty());
}

/// `[input] color` saved in the config file takes effect in the open
/// window, on what is already typed.
#[test]
fn saving_the_color_switch_repaints_what_is_typed() {
    let scratch = Scratch::new("live-input");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    t.feed(0, b"\x1b]7770;names;ls\x1b\\");
    t.type_text("ls -l");
    assert!(!t.app.input_paint.is_empty());
    let file = scratch.dir().join("config.toml");
    std::fs::write(
        &file,
        SHIPPED_CONFIG.replacen("color = true", "color = false", 1),
    )
    .unwrap();
    t.look();
    assert!(!t.app.config.input.color);
    assert!(t.app.input_paint.is_empty(), "still painted");
}

/// A blinking cursor turns over about twice a second, asks the loop
/// back for each turn, and shows at once when a key is pressed. One
/// that does not blink asks for nothing.
#[test]
fn a_blinking_cursor_turns_over_and_wakes_on_a_key() {
    let Some(mut t) = TestApp::new() else { return };
    let now = t.app.now();
    assert!(t.app.cursor_on && t.app.cursor_turns_at.is_none());
    t.app.run_timers(now + crate::app::CURSOR_BLINK * 3);
    assert!(t.app.cursor_on, "a steady cursor stays");

    t.app.config.cursor.blink = true;
    t.app.config.cursor.style = "underline".into();
    t.app.apply_cursor_look();
    let turns = t.app.cursor_turns_at.expect("a turn is due");
    assert!(
        t.app.run_timers(now).is_some_and(|next| next <= turns),
        "the loop is asked back for it"
    );
    t.app.run_timers(turns);
    assert!(!t.app.cursor_on, "off for its half");
    t.type_text("l");
    assert!(t.app.cursor_on, "a key shows it at once");
    let turns = t.app.cursor_turns_at.unwrap();
    t.app.run_timers(turns);
    t.app.run_timers(t.app.cursor_turns_at.unwrap());
    assert!(t.app.cursor_on, "and on again a turn later");

    t.app.config.cursor.blink = false;
    t.app.apply_cursor_look();
    assert!(t.app.cursor_on && t.app.cursor_turns_at.is_none());
}

/// A cursor style Flux does not have is refused when saved, and said.
#[test]
fn a_cursor_style_flux_does_not_have_is_refused() {
    let scratch = Scratch::new("live-cursor");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let with = |style: &str| {
        SHIPPED_CONFIG.replacen("style = \"block\"", &format!("style = \"{style}\""), 1)
    };
    std::fs::write(&file, with("underline")).unwrap();
    t.look();
    assert_eq!(t.app.config.cursor.style, "underline");
    t.app.notices.drop_passing();
    std::fs::write(&file, with("wobbly")).unwrap();
    t.look();
    assert_eq!(t.app.config.cursor.style, "underline", "what was in force");
    assert!(
        t.notice_text().contains("[cursor] style"),
        "{:?}",
        t.notice_text()
    );
}

/// A working tab's entry has a bar along its foot: a piece that
/// slides across and starts again, redrawn frame by frame; or, when
/// the program says how far along it is, a bar filled that far. With
/// motion off nothing slides, and an idle tab has no bar.
#[test]
fn a_working_tab_has_a_bar_that_slides_or_fills() {
    let Some(mut t) = TestApp::new() else { return };
    assert_eq!(first_sweep(&t), None, "idle");
    assert!(!t.app.sweeping);

    a_working_tab_slides_and_asks_for_frames(&mut t);
    a_known_progress_fills_the_bar_and_holds_it_still(&mut t);
    with_motion_off_nothing_slides(&mut t);
    a_frame_of_the_bar_moves_the_bar_and_nothing_else(&mut t);
    a_hidden_window_owes_no_frames(&mut t);
    a_hidden_sidebar_owes_no_frames(&mut t);

    // Done: no bar, and no more frames.
    assert_eq!(first_sweep(&t), None);
    assert!(!t.app.sweeping);
}

/// The bar on the first tab's entry.
fn first_sweep(t: &TestApp) -> Option<flux_renderer::Sweep> {
    t.app.last_sidebar.clone().unwrap().0[0].sweep
}

/// A command starts: the bar slides, the loop is asked back for the
/// next frame, and the piece has moved by then.
fn a_working_tab_slides_and_asks_for_frames(t: &mut TestApp) {
    t.feed(0, b"make\r\n");
    t.feed(0, RUNNING);
    let Some(flux_renderer::Sweep::Sliding(at)) = first_sweep(t) else {
        panic!("a working tab slides: {:?}", first_sweep(t));
    };
    assert!(t.app.sweeping);
    // The loop is asked back for the next frame, and the piece moves.
    let now = t.app.now();
    assert!(
        t.app
            .run_timers(now)
            .is_some_and(|next| next <= now + crate::app::SWEEP_FRAME)
    );
    t.app.run_timers(now + crate::app::SWEEP_CROSSING / 4);
    let Some(flux_renderer::Sweep::Sliding(later)) = first_sweep(t) else {
        panic!("still sliding");
    };
    assert!((later - at).abs() > 0.1, "it moved: {at} then {later}");
}

/// The program says it is 40% done: the bar says so, and holds still.
fn a_known_progress_fills_the_bar_and_holds_it_still(t: &mut TestApp) {
    t.feed(0, b"\x1b]7501;state=working:progress=40\x07");
    assert_eq!(first_sweep(t), Some(flux_renderer::Sweep::Filled(0.4)));
    assert!(!t.app.sweeping, "nothing slides: no frames are owed");
    t.feed(0, b"\x1b]7501;state=working\x07");
}

/// Motion off: no sliding piece.
fn with_motion_off_nothing_slides(t: &mut TestApp) {
    t.app.config.sidebar.animate = false;
    t.app.update_sidebar();
    assert_eq!(first_sweep(t), None);
    assert!(!t.app.sweeping);
    t.app.config.sidebar.animate = true;
}

/// A frame of the bar moves the bar and asks nothing else of the
/// entries: they are as they were.
fn a_frame_of_the_bar_moves_the_bar_and_nothing_else(t: &mut TestApp) {
    t.app.update_sidebar();
    assert!(t.app.sweeping);
    let before = t.app.last_sidebar.clone().unwrap().0;
    t.app
        .advance_sweep(t.app.now() + crate::app::SWEEP_CROSSING / 3);
    let after = t.app.last_sidebar.clone().unwrap().0;
    assert_ne!(before[0].sweep, after[0].sweep, "the bar moved");
    assert_eq!(before[0].title, after[0].title);
}

/// A window nobody can see owes no frames; back in view, it does.
fn a_hidden_window_owes_no_frames(t: &mut TestApp) {
    let now = t.app.now();
    t.app.window_hidden = true;
    assert!(
        t.app
            .run_timers(now)
            .is_none_or(|next| next > now + crate::app::SWEEP_FRAME * 2),
        "frames asked for a hidden window"
    );
    t.app.window_hidden = false;
    assert!(
        t.app
            .run_timers(now)
            .is_some_and(|next| next <= now + crate::app::SWEEP_FRAME)
    );
}

/// The sidebar hidden while the tab works, and the work done
/// meanwhile: no frames are owed for a bar that is not there.
fn a_hidden_sidebar_owes_no_frames(t: &mut TestApp) {
    t.act(Action::ToggleSidebar);
    assert!(!t.app.sweeping, "sliding in a hidden sidebar");
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    assert!(!t.app.sweeping);
    t.act(Action::ToggleSidebar);
}

/// A program running in the terminal is sent modified keys the old
/// way until it asks for the newer one; then Shift+Enter is told
/// apart from Enter — what Claude Code needs to start a new line.
#[test]
fn a_running_program_is_sent_keys_as_it_asked_for_them() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"claude\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h");
    assert!(t.app.raw_mode());
    let sent = |t: &TestApp, from: usize| t.written(0).get(from..).unwrap().to_string();

    // Asked whether it speaks the protocol, Flux says yes: nothing on.
    t.feed(0, b"\x1b[?u");
    assert_eq!(sent(&t, 0), "\x1b[?0u");

    // The old way: what it can say, it says; Shift+Enter is Enter.
    let at = t.written(0).len();
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Tab));
    t.chord(ModifiersState::CONTROL, Key::Named(NamedKey::ArrowRight));
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.key(NamedKey::F5);
    assert_eq!(sent(&t, at), "\x1b[Z\x1b[1;5C\r\x1b[15~");

    // The program turns on "tell keys apart" (with "alternate keys",
    // as Claude Code did when captured on 2026-12-15: `CSI > 5 u`).
    t.feed(0, b"\x1b[>5u");
    let at = t.written(0).len();
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    t.key(NamedKey::Enter);
    t.key(NamedKey::Escape);
    t.type_text("a");
    assert_eq!(sent(&t, at), "\x1b[13;2u\r\x1b[27ua");

    // And off again when it leaves.
    t.feed(0, b"\x1b[<u");
    let at = t.written(0).len();
    t.chord(ModifiersState::SHIFT, Key::Named(NamedKey::Enter));
    assert_eq!(sent(&t, at), "\r");
}

impl TestApp {
    /// Collect what Cmd+clicks hand to the desktop instead of
    /// opening it.
    fn catch_opens(&mut self) -> Arc<Mutex<Vec<crate::app::links::Open>>> {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let sink = opened.clone();
        self.app.opener = Arc::new(move |what| {
            sink.lock().unwrap().push(what.clone());
            Ok(())
        });
        opened
    }

    /// The middle of the cell at (`row`, `col`) of the focused pane's
    /// output, as it is drawn.
    fn cell_center(&self, row: usize, col: usize) -> (f64, f64) {
        let metrics = self.app.renderer.as_ref().unwrap().cell_metrics();
        // Find it by asking where a known cell is: walk the pane's
        // area until `pixel_to_cell` says this one.
        let viewport = self.app.mux.focused_pane().unwrap().viewport;
        let x = f64::from(viewport.x + (num::f32_from_usize(col) + 0.5) * metrics.width);
        let mut y = f64::from(viewport.y) + f64::from(metrics.height) * 0.5;
        #[expect(
            clippy::while_float,
            reason = "walks down the pane a cell's height at a time; the bound is the pane's bottom edge in pixels, not a count"
        )]
        while y < f64::from(viewport.y + viewport.height) {
            let at = self.app.pixel_to_cell(PhysicalPosition::new(x, y));
            if at.is_some_and(|cell| cell.row == row && cell.col == col) {
                return (x, y);
            }
            y += f64::from(metrics.height);
        }
        panic!("cell ({row}, {col}) is not on screen");
    }

    fn cmd_click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.app.modifiers = ModifiersState::SUPER;
        self.mouse_down();
        self.mouse_up();
        self.app.modifiers = ModifiersState::empty();
    }
}

/// A URL in output is underlined, and Cmd+click hands it to the
/// desktop and says so; a plain click does not. A path that exists
/// opens in the editor, a folder is shown, and a word that names
/// nothing opens nothing.
#[test]
fn cmd_click_opens_the_link_under_the_pointer() {
    use crate::app::links::Open;
    let Some(mut t) = TestApp::new() else { return };
    let folder = std::env::temp_dir().join(format!("flux-click-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("src/main.rs"), "x").unwrap();
    t.cd(0, &folder);
    let opened = t.catch_opens();
    t.feed(0, RUNNING);
    t.feed(
        0,
        b"see https://example.com/docs. and src/main.rs:42:7 or src or nope.rs\r\n",
    );
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);

    // Underlined, to the last character of the URL and no further.
    let grid = t.app.pane_mut().unwrap().terminal.grid_snapshot();
    let link = grid.links.first().expect("a link").clone();
    assert_eq!(link.target, "https://example.com/docs");
    let (row, first_col) = link.cells[0];
    let underlined = |col| {
        grid.get(row, col)
            .flags
            .contains(flux_types::CellFlags::UNDERLINE)
    };
    assert!(underlined(first_col) && underlined(first_col + 23));
    assert!(
        !underlined(first_col + 24),
        "the full stop is not the link's"
    );

    // A plain click opens nothing.
    let (x, y) = t.cell_center(row, first_col + 5);
    t.click(x, y);
    assert!(opened.lock().unwrap().is_empty());

    t.cmd_click(x, y);
    assert_eq!(
        opened.lock().unwrap().as_slice(),
        [Open::Url("https://example.com/docs".into())]
    );
    assert_eq!(
        t.notice_text(),
        "opening example.com — https://example.com/docs",
        "the host first"
    );

    // `src/main.rs:42:7` starts 4 after the URL's full stop and "and".
    let path_col = first_col + 24 + 1 + 4 + 2;
    let (x, y) = t.cell_center(row, path_col);
    t.cmd_click(x, y);
    let (x, y) = t.cell_center(row, path_col + 20);
    t.cmd_click(x, y);
    let (x, y) = t.cell_center(row, path_col + 27);
    t.cmd_click(x, y);
    assert_eq!(
        opened.lock().unwrap()[1..],
        [
            Open::File(folder.join("src/main.rs")),
            Open::Folder(folder.join("src")),
        ],
        "a file, a folder, and nothing for a word that names nothing"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A link a program marked itself (OSC 8) opens where it leads, which
/// is what the notice names; one that leads somewhere Flux does not
/// open is refused, and said. A program that asked for the mouse is
/// sent nothing of a Cmd+click on a link.
#[test]
fn a_marked_link_opens_where_it_leads_or_not_at_all() {
    use crate::app::links::Open;
    let Some(mut t) = TestApp::new() else { return };
    let opened = t.catch_opens();
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1006h\x1b[H");
    t.feed(
        0,
        b"\x1b]8;;https://real.example/x\x1b\\click here\x1b]8;;\x1b\\ \
\x1b]8;;javascript:alert(1)\x1b\\safe.example\x1b]8;;\x1b\\ plain",
    );
    let sent = t.written(0);
    let (x, y) = t.cell_center(0, 2);
    t.cmd_click(x, y);
    assert_eq!(
        opened.lock().unwrap().as_slice(),
        [Open::Url("https://real.example/x".into())]
    );
    assert_eq!(
        t.notice_text(),
        "opening real.example — https://real.example/x"
    );

    let (x, y) = t.cell_center(0, 13);
    t.cmd_click(x, y);
    assert_eq!(opened.lock().unwrap().len(), 1, "nothing more was opened");
    assert!(
        t.notice_text()
            .starts_with("not opened: javascript:alert(1)"),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(t.written(0), sent, "the program was sent the clicks");

    // A `file:` link is a path here or nothing. With a host in it
    // the desktop would drop the host and open the path as if it had
    // been double-clicked: it is never handed over. And a link that
    // reads as one site and leads to another is refused.
    let app = if cfg!(target_os = "macos") {
        "/System/Applications/Calculator.app"
    } else {
        "/usr/bin"
    };
    t.feed(
        0,
        format!("\r\nfile://evil.example{app} file://localhost:1{app}").as_bytes(),
    );
    t.feed(
        0,
        b"\x1b[7;1H\x1b]8;;https://evil.example/x\x1b\\https://bank.example/login\x1b]8;;\x1b\\",
    );
    let before = t.written(0);
    for (row, col, says) in [
        (1, 3, "is not a file here"),
        (1, 60, "is not a file here"),
        (6, 3, "it says bank.example but leads to evil.example"),
    ] {
        let (x, y) = t.cell_center(row, col);
        t.cmd_click(x, y);
        assert_eq!(opened.lock().unwrap().len(), 1, "something was opened");
        assert!(t.notice_text().contains(says), "{:?}", t.notice_text());
    }
    assert_eq!(t.written(0), before);

    // Where there is no link, Cmd+click is a click like any other.
    let (x, y) = t.cell_center(0, 25);
    t.cmd_click(x, y);
    assert_ne!(t.written(0), sent, "the program did not get its click");
}

/// Up at the prompt opens the history panel above the input bar:
/// the commands run before, the one stood on lit. It follows the
/// arrows, and goes when a command is taken or the walk is left.
#[test]
fn walking_back_through_history_shows_it_as_a_list() {
    let Some(mut t) = TestApp::new() else { return };
    let rows = |t: &TestApp| t.app.renderer.as_ref().unwrap().history_rows();
    for command in ["git pull", "cargo build", "ls -la"] {
        t.type_text(command);
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }
    assert_eq!(rows(&t), None, "not while a new command is typed");
    t.type_text("dra");
    assert_eq!(rows(&t), None);

    t.key(NamedKey::ArrowUp);
    let (top, tall, count) = rows(&t).expect("the panel");
    assert_eq!(count, 3);
    assert_eq!(t.input(), "ls -la");
    // It stands on the input bar, above it.
    let pane = t.app.mux.focused_pane().unwrap().viewport;
    let bottom = top + tall * (num::f32_from_usize(count) + 2.0);
    assert!(bottom <= pane.y + pane.height && bottom > pane.y + pane.height * 0.5);

    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "git pull");
    assert!(rows(&t).is_some());
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "cargo build");

    // Esc leaves the walk: the draft is back and the panel gone.
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "dra");
    assert_eq!(rows(&t), None);

    // Enter on a recalled command runs it, and the panel goes.
    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::Enter);
    assert!(t.written(0).ends_with("ls -la\r") || t.written(0).ends_with("ls -la\n"));
    assert_eq!(rows(&t), None);
}

/// Ctrl+R searches the history: the panel shows the commands that
/// hold what is typed, the arrows move through them, Enter runs the
/// one stood on, and Esc puts back what was being typed.
#[test]
fn ctrl_r_searches_the_history() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["git pull", "cargo build", "git push", "ls -la"] {
        t.type_text(command);
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }
    let sent = t.written(0).len();
    t.type_text("dra");
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert_eq!(t.history_count(), Some(0), "nothing holds `dra`");
    assert_eq!(t.written(0).len(), sent, "Ctrl+R was sent to the shell");

    the_search_narrows_as_typed_and_the_arrows_walk_it(&mut t);
    shift_and_half_an_accent_do_not_end_the_search(&mut t);

    // Esc: the draft is back, the panel gone.
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "dra");
    assert_eq!(t.history_count(), None);

    enter_on_a_search_that_matches_nothing_runs_nothing(&mut t, sent);
    enter_runs_the_command_the_search_stands_on(&mut t, sent);
}

impl TestApp {
    /// The history panel's rows as drawn: where the first starts,
    /// how tall one is, and how many. `None` with no panel.
    fn history_rows(&self) -> Option<(f32, f32, usize)> {
        self.app.renderer.as_ref().unwrap().history_rows()
    }

    /// How many rows the history panel shows. `None` with no panel.
    fn history_count(&self) -> Option<usize> {
        self.history_rows().map(|(.., count)| count)
    }

    /// The whole history panel as drawn. `None` with no panel.
    fn history_panel(&self) -> Option<flux_types::Rect> {
        self.app.renderer.as_ref().unwrap().history_panel_rect()
    }
}

/// With the draft rubbed out the panel shows everything; typing
/// narrows it to what holds the words, newest first, and the arrows
/// and a second Ctrl+R move through those.
fn the_search_narrows_as_typed_and_the_arrows_walk_it(t: &mut TestApp) {
    for _ in 0..3 {
        t.key(NamedKey::Backspace);
    }
    assert_eq!(t.history_count(), Some(4), "everything");
    t.type_text("git p");
    assert_eq!(t.history_count(), Some(2));
    assert_eq!(t.input(), "git push", "the newest match");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "git pull");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "git push");
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert_eq!(t.input(), "git pull", "Ctrl+R again is the one before");
    assert_eq!(t.history_count(), Some(2), "and the search goes on");
}

/// A capital letter: Shift goes down first, and is not a key that
/// ends the search. The first half of an accent is not one either.
fn shift_and_half_an_accent_do_not_end_the_search(t: &mut TestApp) {
    t.chord(ModifiersState::SHIFT, Key::Character("u".into()));
    assert_eq!(t.app.input_ref().unwrap().search_query(), Some("git pU"));
    assert_eq!(t.history_count(), Some(2), "any case matches");
    t.key(NamedKey::Backspace);
    // The first half of an accent is not one either.
    t.press(Key::Dead(Some('´')), None);
    assert_eq!(t.history_count(), Some(2));
}

/// Enter on a search that matches nothing runs nothing: the box
/// showed the draft and the search words run together, which is no
/// command anyone asked for. The search ends, the draft is back, and
/// a second Enter is an ordinary one. `sent` is how much the shell
/// had been sent before the search.
fn enter_on_a_search_that_matches_nothing_runs_nothing(t: &mut TestApp, sent: usize) {
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.type_text("x");
    assert_eq!(t.input(), "drax");
    assert_eq!(t.history_count(), Some(0));
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0).len(), sent, "something was run");
    assert_eq!(t.input(), "dra");
    assert_eq!(t.history_count(), None);
}

/// Enter runs the command stood on.
fn enter_runs_the_command_the_search_stands_on(t: &mut TestApp, sent: usize) {
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    for _ in 0..3 {
        t.key(NamedKey::Backspace);
    }
    t.type_text("cargo");
    t.key(NamedKey::Enter);
    assert!(
        t.written(0).get(sent..).unwrap().starts_with("cargo build"),
        "{:?}",
        t.written(0).get(sent..).unwrap()
    );
    assert_eq!(t.history_count(), None);
}

/// The panel is cut to the room above the input bar. Over a pane
/// above its own it may stand, as a menu does; over the title bar
/// or its own input bar, never. With no room there is no panel.
#[test]
fn the_history_panel_is_cut_to_the_room_there_is() {
    let Some(mut t) = TestApp::new() else { return };
    for i in 0..12 {
        t.type_text(&format!("echo {i}"));
        t.key(NamedKey::Enter);
        t.feed(0, RUNNING);
        t.feed(0, &finished(0));
        t.feed(0, PROMPT);
    }
    let panes_top = t.app.mux.focused_pane().unwrap().viewport.y;
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.history_count(), Some(9), "room for all");
    t.key(NamedKey::Escape);

    // The top pane of two: half the window above its bar.
    t.act(Action::SplitDown);
    t.feed(1, PROMPT);
    assert!(t.app.focus_pane_direction(0, -1), "to the top pane");
    t.app.handle_resize(1600, 900);
    the_panel_over_the_top_pane_is_cut_to_fit(&mut t, panes_top);
    the_panel_of_the_pane_below_stands_over_the_one_above(&mut t, panes_top);

    // No room above the bar at all: no panel, and the walk works.
    t.app.handle_resize(1600, 380);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo 11");
    assert_eq!(t.history_rows(), None);
    assert_eq!(t.history_panel(), None);
}

/// In the top pane of two the panel has fewer rows than it would
/// like: it starts below the top of the panes, ends where the input
/// bar begins, wastes no room, and stays that tall as the walk moves.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_panel_over_the_top_pane_is_cut_to_fit(t: &mut TestApp, panes_top: f32) {
    let cell = t.app.renderer.as_ref().unwrap().cell_metrics().height;
    let pane = t.app.mux.focused_pane().unwrap().viewport;
    assert_eq!(pane.y, panes_top);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "echo 11");
    let (_, _, count) = t.history_rows().expect("a panel, cut down");
    assert!((1..9).contains(&count), "{count} rows");
    let panel = t.history_panel().unwrap();
    assert!(
        panel.y >= panes_top,
        "its top ({}) is above the panes ({panes_top})",
        panel.y
    );
    // It ends where the input bar begins, and one more row would
    // not have fitted.
    let bar_top = pane.y + pane.height - cell * 3.0;
    assert!((panel.y + panel.height - bar_top).abs() < 1.0);
    let (_, row_h) = t.app.renderer.as_ref().unwrap().history_measures();
    assert!(panel.y - row_h < panes_top, "room was left unused");
    // Walking above what is shown moves the list, still that tall.
    for _ in 0..count + 2 {
        t.key(NamedKey::ArrowUp);
    }
    assert_eq!(t.history_count(), Some(count));
    t.key(NamedKey::Escape);
}

/// From the pane below, it stands over the pane above: a pane's own
/// height is not the limit.
fn the_panel_of_the_pane_below_stands_over_the_one_above(t: &mut TestApp, panes_top: f32) {
    assert!(t.app.focus_pane_direction(0, 1), "to the bottom pane");
    let below = t.app.mux.focused_pane().unwrap().viewport;
    t.key(NamedKey::ArrowUp);
    let (_, _, count) = t.history_rows().expect("a panel");
    assert_eq!(count, 9, "room for all, over the pane above");
    let panel = t.history_panel().unwrap();
    assert!(panel.y < below.y && panel.y >= panes_top);
    t.key(NamedKey::Escape);
    assert!(t.app.focus_pane_direction(0, -1));
}

/// The row stood on is lit, and in a pane too narrow for a command
/// and its time the time is left out, not drawn over the command.
#[test]
fn the_history_panel_lights_the_command_stood_on() {
    let Some(mut t) = TestApp::new() else { return };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let history = t.app.base_history.clone();
    for (ago, command) in [(7_200, "git pull"), (3_600, "cargo build"), (60, "ls")] {
        history.append_at(command.into(), Some(now - ago));
    }
    t.key(NamedKey::ArrowUp);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo build");
    let (top, tall, count) = t.app.renderer.as_ref().unwrap().history_rows().unwrap();
    assert_eq!(count, 3);
    let pane = t.app.mux.focused_pane().unwrap().viewport;
    let lit = rgb(t.app.theme.ui.popup_selected_bg);
    let plain = rgb(t.app.theme.ui.popup_bg);
    assert_ne!(lit, plain);
    t.app.update_display();
    let frame = t.app.renderer.as_mut().unwrap().capture().unwrap();
    // Just inside the right edge of each row, past any text.
    let x = num::u32_from_f32(pane.x + pane.width * 0.6);
    let row = |index: usize| {
        frame.pixel(
            x,
            num::u32_from_f32(top + tall * (num::f32_from_usize(index) + 0.5)),
        )
    };
    assert_eq!(row(0), plain);
    assert_eq!(row(1), lit, "the row stood on");
    assert_eq!(row(2), plain);
}

/// The history search and the completion menu are never both up, and
/// the panel is not drawn over the menu.
#[test]
fn the_history_panel_and_the_completion_menu_take_turns() {
    let Some(mut t) = TestApp::new() else { return };
    let rows = |t: &TestApp| t.app.renderer.as_ref().unwrap().history_rows();
    let dir = std::env::temp_dir().join(format!("flux-harness-hist-{}", std::process::id()));
    for name in ["alpha", "albatross"] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    t.app.base_history.append("cd al".into());
    t.app.base_history.append("ls".into());

    // Ctrl+R with the menu up: the menu goes, the search has the keys.
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.popup, PopupState::Autocomplete));
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert!(matches!(t.app.popup, PopupState::Hidden));
    assert_eq!(t.app.input_ref().unwrap().search_query(), Some("cd al"));
    assert!(rows(&t).is_some());
    t.key(NamedKey::ArrowUp);
    assert!(rows(&t).is_some(), "Up moved in the search, not a menu");

    // Tab leaves the search with the command in the box and opens
    // the menu on it: the panel gives way.
    t.key(NamedKey::Tab);
    assert_eq!(t.input(), "cd al");
    assert!(matches!(t.app.popup, PopupState::Autocomplete));
    assert_eq!(rows(&t), None, "the panel is under the menu");
    t.key(NamedKey::Escape);
    assert!(matches!(t.app.popup, PopupState::Hidden));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Ctrl+C, an edit, and an action each end a walk or a search, and
/// the panel goes with it.
#[test]
fn leaving_a_recall_takes_the_history_panel_down() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["git pull", "cargo build"] {
        t.app.base_history.append(command.into());
    }
    ctrl_c_abandons_a_walk_and_esc_brings_nothing_back(&mut t);
    ctrl_c_ends_a_search(&mut t);
    typing_onto_a_recalled_command_makes_it_a_new_one(&mut t);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    an_action_ends_a_search_before_it_acts(&mut t);
}

/// Ctrl+C: the line is abandoned, and Esc brings nothing back.
fn ctrl_c_abandons_a_walk_and_esc_brings_nothing_back(t: &mut TestApp) {
    t.type_text("draft");
    t.key(NamedKey::ArrowUp);
    assert!(t.history_rows().is_some());
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    assert_eq!(t.history_rows(), None);
    let sent = t.written(0);
    t.key(NamedKey::Escape);
    assert_eq!(t.input(), "", "no old draft");
    assert_eq!(t.written(0), format!("{sent}\x1b"), "nothing to dismiss");
}

/// Ctrl+C in a search.
fn ctrl_c_ends_a_search(t: &mut TestApp) {
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    assert!(t.history_rows().is_some());
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    assert_eq!(t.input(), "");
    assert_eq!(t.history_rows(), None);
}

/// Typing onto a recalled command makes it a new one.
fn typing_onto_a_recalled_command_makes_it_a_new_one(t: &mut TestApp) {
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo build");
    t.type_text(" --release");
    assert_eq!(t.input(), "cargo build --release");
    assert_eq!(t.history_rows(), None);
}

/// An action (here Undo) ends a search first; it does not act
/// behind it.
fn an_action_ends_a_search_before_it_acts(t: &mut TestApp) {
    t.type_text("dra");
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.key(NamedKey::Backspace);
    t.key(NamedKey::Backspace);
    t.key(NamedKey::Backspace);
    assert_eq!(t.input(), "cargo build");
    t.act(Action::Undo);
    assert_eq!(t.app.input_ref().unwrap().search_query(), None);
    assert_eq!(t.input(), "dra", "the search was undone");
    assert_eq!(t.history_rows(), None);
}

/// Every pane has the one history: a command run in one pane is
/// there in the others at once, and in panes opened later.
#[test]
fn panes_share_one_history() {
    let Some(mut t) = split_app() else { return };
    t.feed(1, PROMPT);
    t.type_text("cargo test");
    t.key(NamedKey::Enter);
    t.feed(1, RUNNING);
    t.feed(1, &finished(0));
    t.feed(1, PROMPT);

    assert!(t.app.focus_pane_direction(-1, 0), "to the left pane");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo test");
    t.key(NamedKey::Escape);
    t.type_text("git push");
    t.key(NamedKey::Enter);

    t.app.new_tab();
    t.feed(2, PROMPT);
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "git push");
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "cargo test");
}

/// A click on a row of the history panel puts that command in the
/// input box, to edit or run, and takes the panel down. A click
/// anywhere else on the panel is not a click on the pane under it.
#[test]
fn a_click_on_a_history_row_takes_that_command() {
    let Some(mut t) = TestApp::new() else { return };
    for command in ["git pull", "cargo build", "ls -la"] {
        t.app.base_history.append(command.into());
    }
    t.feed(0, b"some output to select\r\n");
    t.type_text("draft");
    t.key(NamedKey::ArrowUp);
    let renderer = t.app.renderer.as_ref().unwrap();
    let (top, row_h, count) = renderer.history_rows().unwrap();
    let panel = renderer.history_panel_rect().unwrap();
    assert_eq!(count, 3);
    let x = f64::from(panel.x + panel.width * 0.5);

    // The title row: nothing happens, and the block under the panel
    // is not picked out.
    t.click(x, f64::from(panel.y + 4.0));
    assert_eq!(t.input(), "ls -la");
    assert!(t.app.renderer.as_ref().unwrap().history_rows().is_some());
    assert!(!t.app.terminal().unwrap().has_block_selection());

    // The middle row.
    t.click(x, f64::from(top + row_h * 1.5));
    assert_eq!(t.input(), "cargo build");
    assert_eq!(t.app.renderer.as_ref().unwrap().history_rows(), None);
    assert!(!t.app.input_ref().unwrap().is_in_history_recall());
    let sent = t.written(0);
    t.type_text(" --release");
    t.key(NamedKey::Enter);
    assert!(
        t.written(0)
            .get(sent.len()..)
            .unwrap()
            .starts_with("cargo build --release")
    );
}

/// The completion menu is a card of rows, each a name and its kind,
/// with a second card beside it that says more about the row stood
/// on. A click on a row fills that name in.
#[test]
fn the_completion_menu_says_more_about_the_entry_stood_on() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-menu-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(dir.join("alpha/inner")).unwrap();
    std::fs::write(dir.join("alpha/one.rs"), "x").unwrap();
    std::fs::write(dir.join("alps.txt"), vec![b'x'; 2_500]).unwrap();
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    t.type_text("cat al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.popup, PopupState::Autocomplete));

    let (rows, row_h) = the_menu_has_a_card_for_the_row_stood_on(&mut t);
    // A click on the first row fills it in and closes the menu; the
    // command is not run.
    t.click(
        f64::from(rows.x + rows.width * 0.5),
        f64::from(rows.y + row_h * 0.5),
    );
    assert_eq!(t.input(), "cat alpha/");
    assert!(matches!(t.app.popup, PopupState::Hidden));
    assert!(!t.written(0).contains('\r'));
    let renderer = t.app.renderer.as_ref().unwrap();
    assert_eq!(renderer.autocomplete_rows(), None);
    assert_eq!(renderer.autocomplete_detail_rect(), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What the card beside the completion menu says.
fn menu_card(t: &TestApp) -> flux_renderer::MenuDetail {
    t.app.menu_detail.clone().unwrap().1
}

/// The menu of two names stands above the input bar inside its pane,
/// with a card beside it for the row stood on; Down moves the card
/// to the next row. Returns the menu's rows and the height of one.
fn the_menu_has_a_card_for_the_row_stood_on(t: &mut TestApp) -> (flux_types::Rect, f32) {
    assert_eq!(menu_card(t).path, "alpha/");
    assert_eq!(menu_card(t).facts[0], "Directory · 2 items");
    let renderer = t.app.renderer.as_ref().unwrap();
    let (rows, row_h, count) = renderer.autocomplete_rows().unwrap();
    assert_eq!(count, 2);
    let card = renderer.autocomplete_detail_rect().expect("the card");
    assert!(card.x >= rows.x + rows.width, "beside the menu");
    // The menu stands above the input bar, inside its pane.
    let pane = t.app.mux.focused_pane().unwrap().viewport;
    assert!(rows.x >= pane.x && rows.x + rows.width <= pane.x + pane.width);
    assert!(rows.y + rows.height <= pane.y + pane.height);

    t.key(NamedKey::ArrowDown);
    assert_eq!(menu_card(t).path, "alps.txt");
    assert_eq!(menu_card(t).facts[0], "File · 2.5 KB");
    (rows, row_h)
}

/// The interface's text size is on a settings page of its own: the
/// page resizes under the pointer as it changes, so pressing again
/// where "+" was must never change some other setting. The config a
/// window starts with sizes the interface too.
#[test]
fn the_interface_size_stepper_changes_nothing_else() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let section = crate::settings::sections()
        .iter()
        .position(|(_, rows)| rows == &[crate::settings::Setting::UiSize])
        .expect("a page with the interface size alone on it");
    let (x, y) = t.settings_section(section);
    t.click(x, y);
    let before = t.app.config.clone();
    let entry = t.app.renderer.as_ref().unwrap().sidebar_entry_height();

    let (x, y) = t.settings_part(0, flux_renderer::RowPart::More);
    for _ in 0..12 {
        t.click(x, y);
    }
    let after = t.app.config.clone();
    assert!(after.ui.font_size > 13.0 && after.ui.font_size <= 20.0);
    let mut same_but_size = after.clone();
    same_but_size.ui = before.ui.clone();
    assert_eq!(
        format!("{same_but_size:?}"),
        format!("{before:?}"),
        "another setting was changed"
    );
    let grown = t.app.renderer.as_ref().unwrap().sidebar_entry_height();
    assert!(
        (grown / entry - after.ui.font_size / 13.0).abs() < 0.03,
        "the sidebar is drawn at the new size"
    );

    // A window that starts with a size in its config is drawn at it.
    let Some(mut started) = TestApp::bare_with(|config| config.ui.font_size = 19.5) else {
        return;
    };
    started.app.new_tab();
    let at_start = started
        .app
        .renderer
        .as_ref()
        .unwrap()
        .sidebar_entry_height();
    assert!(
        (at_start / entry - 1.5).abs() < 0.03,
        "{at_start} from {entry}"
    );
}

/// A menu with more entries than fit above the cursor shows the ones
/// that fit, the one stood on among them. It never covers the line
/// being typed or runs off the top, at any interface size.
#[test]
fn the_completion_menu_shows_only_what_fits_above_the_cursor() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-fit-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    for i in 0..12 {
        std::fs::create_dir_all(dir.join(format!("entry{i:02}"))).unwrap();
    }
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    let check = |t: &mut TestApp, what: &str| {
        t.app.update_input_display();
        let pane = t.app.mux.focused_pane().unwrap().viewport;
        let cell = t.app.renderer.as_ref().unwrap().cell_metrics().height;
        let cursor_row = pane.y + pane.height - cell * 2.0;
        let renderer = t.app.renderer.as_ref().unwrap();
        let (card, _, count) = match (renderer.autocomplete_rect(), renderer.autocomplete_rows()) {
            (Some(card), Some((_, row_h, count))) => (card, row_h, count),
            other => panic!("{what}: no menu: {other:?}"),
        };
        assert!(card.y >= pane.y, "{what}: off the top: {card:?}");
        assert!(
            card.y + card.height <= cursor_row,
            "{what}: over the line being typed: {card:?} against {cursor_row}"
        );
        count
    };
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert_eq!(check(&mut t, "roomy"), 12);

    t.app.handle_resize(1600, 600);
    let few = check(&mut t, "short window");
    assert!((1..12).contains(&few), "{few} rows");
    // Walking down past what is shown moves the list: the entry
    // stood on is always among the rows, and a click on a row takes
    // the entry drawn there.
    for _ in 0..few + 2 {
        t.key(NamedKey::ArrowDown);
    }
    assert_eq!(check(&mut t, "walked"), few);
    assert_eq!(t.app.menu_first, 3);
    assert_eq!(
        t.app.menu_detail.clone().unwrap().1.path,
        format!("entry{:02}/", few + 2)
    );
    let (rows, row_h, _) = t
        .app
        .renderer
        .as_ref()
        .unwrap()
        .autocomplete_rows()
        .unwrap();
    t.click(f64::from(rows.x + 30.0), f64::from(rows.y + row_h * 0.5));
    assert_eq!(t.input(), "cd entry03/", "the first row shown");

    // The interface at its largest, in the same short window.
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));
    t.app.config.ui.font_size = 24.0;
    t.app.apply_ui_font();
    t.type_text("cd e");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.popup, PopupState::Autocomplete));
    let large = check(&mut t, "largest interface");
    assert!(large >= 1 && large <= few);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The card beside the menu is looked up afresh each time the menu
/// opens, and stays clear of the sidebar.
#[test]
fn the_completion_card_is_fresh_and_clear_of_the_sidebar() {
    let Some(mut t) = TestApp::new() else { return };
    let dir = std::env::temp_dir().join(format!("flux-harness-card-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a1"), vec![b'x'; 5_000]).unwrap();
    std::fs::write(dir.join("a2"), "x").unwrap();
    t.feed(
        0,
        format!("\x1b]7;file://localhost{}\x1b\\", dir.display()).as_bytes(),
    );
    let facts = |t: &TestApp| t.app.menu_detail.clone().map(|(_, detail)| detail.facts);
    t.type_text("cat a");
    t.key(NamedKey::Tab);
    assert_eq!(facts(&t).unwrap()[0], "File · 5.0 KB");
    t.key(NamedKey::Escape);
    assert_eq!(facts(&t), None, "forgotten when the menu goes");
    std::fs::write(dir.join("a1"), vec![b'x'; 90_000]).unwrap();
    t.key(NamedKey::Tab);
    assert_eq!(facts(&t).unwrap()[0], "File · 90 KB");
    t.key(NamedKey::Escape);
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));

    // The cursor far to the right in a narrow window: the card goes
    // left of the menu, and not under the sidebar.
    t.app.handle_resize(1300, 1000);
    t.type_text(&format!("cat {}a", " ".repeat(28)));
    t.key(NamedKey::Tab);
    let pane = t.app.mux.focused_pane().unwrap().viewport;
    let renderer = t.app.renderer.as_ref().unwrap();
    let menu = renderer.autocomplete_rect().expect("the menu");
    if let Some(card) = renderer.autocomplete_detail_rect() {
        assert!(card.x + card.width <= menu.x, "left of the menu: {card:?}");
        assert!(card.x >= pane.x, "under the sidebar: {card:?} in {pane:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Presses on the panels are theirs alone: a press on the menu's
/// card or the history panel's title is not a click on the block
/// under it, the second press of a double-click on a row is not
/// either, and a slid-out rail over a panel takes the press itself.
#[test]
fn a_press_on_a_panel_is_not_a_click_on_what_is_under_it() {
    let Some(mut t) = TestApp::new() else { return };
    // Output from top to bottom, so that a block is under any point.
    fill_scrollback(&mut t, 0);
    for command in ["git pull", "cargo build", "ls -la"] {
        t.app.base_history.append(command.into());
    }
    let block = |t: &TestApp| t.app.terminal().unwrap().has_block_selection();
    t.key(NamedKey::ArrowUp);
    let renderer = t.app.renderer.as_ref().unwrap();
    let panel = renderer.history_panel_rect().unwrap();
    let (top, row_h, _) = renderer.history_rows().unwrap();
    let x = f64::from(panel.x + panel.width * 0.5);

    // The title row.
    t.click(x, f64::from(panel.y + 4.0));
    assert!(!block(&t), "the block under the title was picked out");
    assert_eq!(t.input(), "ls -la");

    // A double-click on a row: the command is taken once, and the
    // second press does not land on the pane.
    let y = f64::from(top + row_h * 0.5);
    t.click(x, y);
    assert_eq!(t.input(), "git pull");
    assert_eq!(t.app.renderer.as_ref().unwrap().history_rows(), None);
    t.click(x, y);
    assert!(!block(&t), "the second press picked out a block");
    assert!(!t.app.mouse.swallow_release, "the release was let through");
    // A later click there is an ordinary one.
    t.app.mouse.took_row = None;
    t.click(x, y);
    assert!(block(&t));
    t.app.pane_mut().unwrap().terminal.clear_block_selection();
    t.chord(ModifiersState::CONTROL, Key::Character("c".into()));

    // The rail, slid out over the panel: a press on its blank takes
    // no row.
    t.open_rail();
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "ls -la");
    let (top, row_h, _) = t.app.renderer.as_ref().unwrap().history_rows().unwrap();
    let panel = t
        .app
        .renderer
        .as_ref()
        .unwrap()
        .history_panel_rect()
        .unwrap();
    // The first row is "git pull"; the walk stands on the last.
    let (over, y) = (f64::from(panel.x + 20.0), f64::from(top + row_h * 0.5));
    assert!(
        t.app.on_sidebar(over, y),
        "the open rail covers the panel's edge"
    );
    t.click(over, y);
    assert_eq!(t.input(), "ls -la", "a row under the rail was taken");
    assert!(t.app.renderer.as_ref().unwrap().history_rows().is_some());
}

/// The sidebar's right edge can be dragged: the pointer says so, the
/// panes make room as it moves, and the width is in the config when
/// it is let go. The rail has no such edge.
#[test]
fn dragging_the_sidebar_edge_resizes_it_and_saves_the_width() {
    let scratch = Scratch::new("sidebar-drag");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = BeforeTheDrag::of(&t);

    the_pointer_near_the_edge_is_the_two_way_arrow(&mut t, before.edge);
    a_press_and_release_with_no_move_writes_nothing(&mut t, &scratch);
    a_drag_resizes_as_it_moves_and_saves_when_let_go(&mut t, &scratch, &before);
    a_drag_stops_at_the_narrowest_and_the_widest(&mut t, &scratch);
    an_overlay_opening_ends_the_drag(&mut t, &scratch);
    hiding_the_sidebar_ends_the_drag(&mut t);
    a_rail_has_no_edge_to_drag(&mut t);
}

/// How things stood before the sidebar's edge was touched.
struct BeforeTheDrag {
    /// Where the edge was, in pixels from the left.
    edge: f64,
    /// How many columns the pane had.
    cols: usize,
    /// What the shell had been sent.
    sent: String,
}

impl BeforeTheDrag {
    #[expect(
        clippy::float_cmp,
        reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
    )]
    fn of(t: &TestApp) -> Self {
        let edge = f64::from(t.app.sidebar_width_px());
        assert_eq!(edge, 230.0 * f64::from(t.app.screen.scale));
        Self {
            edge,
            cols: t.app.mux.focused_pane().unwrap().terminal.cols(),
            sent: t.written(0),
        }
    }
}

/// Near the edge the pointer is the two-way arrow; away, not.
fn the_pointer_near_the_edge_is_the_two_way_arrow(t: &mut TestApp, edge: f64) {
    t.move_to(edge + 60.0, 400.0);
    assert!(!t.app.mouse.resize_pointer);
    t.move_to(edge + 2.0, 400.0);
    assert!(t.app.mouse.resize_pointer);
}

/// A press and release with no move between changes nothing and
/// writes nothing.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_press_and_release_with_no_move_writes_nothing(t: &mut TestApp, scratch: &Scratch) {
    let config_file = scratch.dir().join("config.toml");
    let changed = |file: &std::path::Path| std::fs::metadata(file).unwrap().modified().unwrap();
    let written = changed(&config_file);
    t.mouse_down();
    assert!(!t.app.mouse.dragging(), "the pane took the press too");
    t.mouse_up();
    assert_eq!(t.app.config.sidebar.width, 230.0);
    assert_eq!(changed(&config_file), written);
}

/// Press, drag 50 points right, let go: the panes make room as the
/// edge moves, the width is written only on release, and the drag
/// was the sidebar's alone.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_drag_resizes_as_it_moves_and_saves_when_let_go(
    t: &mut TestApp,
    scratch: &Scratch,
    before: &BeforeTheDrag,
) {
    let scale = f64::from(t.app.screen.scale);
    t.mouse_down();
    t.move_to(before.edge + 50.0 * scale, 400.0);
    assert_eq!(t.app.config.sidebar.width, 280.0);
    assert!(
        t.app.mux.focused_pane().unwrap().terminal.cols() < before.cols,
        "the pane made room as it moved"
    );
    assert!(
        !TestApp::config_text(scratch).contains("width = 280"),
        "written only when let go"
    );
    t.mouse_up();
    assert!(
        TestApp::config_text(scratch).contains("width = 280"),
        "{}",
        TestApp::config_text(scratch)
    );
    assert_eq!(f64::from(t.app.sidebar_width_px()), 280.0 * scale);
    // The drag was the sidebar's: no text was selected, no block
    // picked out, and the shell heard nothing but its new size.
    assert!(!t.app.terminal().unwrap().has_selection());
    assert!(!t.app.terminal().unwrap().has_block_selection());
    assert_eq!(t.written(0), before.sent);
    // Let go away from the edge, the pointer is the arrow again.
    t.move_to(before.edge + 400.0, 400.0);
    assert!(!t.app.mouse.resize_pointer);
}

/// It stops at the narrowest and the widest the settings allow.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_drag_stops_at_the_narrowest_and_the_widest(t: &mut TestApp, scratch: &Scratch) {
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge, 400.0);
    t.mouse_down();
    t.move_to(5.0, 400.0);
    assert_eq!(t.app.config.sidebar.width, 120.0);
    t.move_to(5_000.0, 400.0);
    assert_eq!(t.app.config.sidebar.width, 480.0);
    t.mouse_up();
    assert!(TestApp::config_text(scratch).contains("width = 480"));
}

/// Something opening over the window mid-drag ends the drag: the
/// width so far is kept and written, and later moves with no button
/// held do not resize anything.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn an_overlay_opening_ends_the_drag(t: &mut TestApp, scratch: &Scratch) {
    let scale = f64::from(t.app.screen.scale);
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge, 400.0);
    t.mouse_down();
    t.move_to(edge - 100.0 * scale, 400.0);
    assert_eq!(t.app.config.sidebar.width, 380.0);
    t.act(Action::CommandPalette);
    t.mouse_up();
    assert_eq!(t.app.mouse.sidebar_drag, None);
    assert!(TestApp::config_text(scratch).contains("width = 380"));
    t.key(NamedKey::Escape);
    t.move_to(900.0, 400.0);
    assert_eq!(t.app.config.sidebar.width, 380.0);
    assert!(!t.app.mouse.resize_pointer);
}

/// Hiding the sidebar mid-drag ends it too.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn hiding_the_sidebar_ends_the_drag(t: &mut TestApp) {
    let edge = f64::from(t.app.sidebar_width_px());
    t.move_to(edge, 400.0);
    t.mouse_down();
    t.act(Action::ToggleSidebar);
    assert_eq!(t.app.mouse.sidebar_drag, None);
    t.move_to(edge + 200.0, 400.0);
    t.mouse_up();
    assert_eq!(t.app.config.sidebar.width, 380.0);
    t.act(Action::ToggleSidebar);
}

/// A rail is as wide as its icons: nothing to drag.
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_rail_has_no_edge_to_drag(t: &mut TestApp) {
    t.act(Action::SidebarRail);
    t.settle_rail();
    let rail = f64::from(t.app.sidebar_width_px());
    t.move_to(rail, 400.0);
    assert!(!t.app.mouse.resize_pointer);
    t.mouse_down();
    t.move_to(rail + 100.0, 400.0);
    t.mouse_up();
    assert_eq!(t.app.config.sidebar.width, 380.0);
}

/// What another terminal has run since Flux started is there when
/// a walk back begins: the shell's history file is read again once
/// it has changed.
#[test]
fn commands_from_other_terminals_are_in_the_history() {
    let Some(mut t) = TestApp::new() else { return };
    let scratch = Scratch::new("shell-history");
    let file = scratch.dir().join("zsh_history");
    std::fs::write(&file, ": 100:0;ls\n").unwrap();
    let mut shell = flux_shell::history::HistoryFile::new(file.clone(), flux_shell::history::zsh);
    assert_eq!(
        t.app.base_history.take_in(shell.read_if_changed().unwrap()),
        1
    );
    t.app.shell_history = Some(shell);

    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "ls");
    // Mid-walk the file is left alone: the list does not move under
    // the arrows.
    std::fs::write(&file, ": 100:0;ls\n: 200:0;vim notes.md\n").unwrap();
    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "ls");
    t.key(NamedKey::ArrowDown);
    assert_eq!(t.input(), "", "nothing newer appeared mid-walk");

    t.key(NamedKey::ArrowUp);
    assert_eq!(t.input(), "vim notes.md", "run in another terminal");
    t.key(NamedKey::Escape);

    std::fs::write(
        &file,
        ": 100:0;ls\n: 200:0;vim notes.md\n: 300:0;make docs\n",
    )
    .unwrap();
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.type_text("make");
    assert_eq!(t.input(), "make docs", "a search reads it too");
}

/// Each sidebar entry carries its kind's icon and the key that goes
/// to it.
#[test]
fn sidebar_entries_say_their_kind_and_their_key() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let (entries, ..) = t.app.last_sidebar.clone().unwrap();
    assert_eq!(entries[0].icon, flux_renderer::Icon::SquareTerminal);
    assert_eq!(entries[1].icon, flux_renderer::Icon::Settings);
    let first = t.app.keymap.chord_for(Action::Tab1).unwrap().to_symbols();
    assert_eq!(entries[0].hint, first);
    assert!(!first.is_empty());
}

/// A number saved in the config that Flux cannot draw with is not
/// taken: the window carries on as it was and says why. These are the
/// values an editor passes through as you type, and the ones that
/// once stopped the window dead.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_saved_value_flux_cannot_draw_with_is_refused() {
    let scratch = Scratch::new("live-bad");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let cols = t.app.mux.focused_pane().unwrap().terminal.cols();
    for (find, bad, what) in [
        ("size = 14.0", "size = 0", "[font] size"),
        ("size = 14.0", "size = 5000.0", "[font] size"),
        ("size = 14.0", "size = nan", "[font] size"),
        ("line_height = 1.2", "line_height = 0", "[font] line_height"),
        (
            "line_height = 1.2",
            "line_height = -1.0",
            "[font] line_height",
        ),
        (
            "line_height = 1.2",
            "line_height = inf",
            "[font] line_height",
        ),
        (
            "padding_horizontal = 10",
            "padding_horizontal = -4",
            "[window] padding_horizontal",
        ),
        ("width = 230", "width = nan", "[sidebar] width"),
        ("width = 230", "width = 100000", "[sidebar] width"),
        ("font_size = 13.0", "font_size = 0", "[ui] font_size"),
        ("font_size = 13.0", "font_size = 300", "[ui] font_size"),
    ] {
        t.app.notices.drop_passing();
        let text = SHIPPED_CONFIG.replacen(find, bad, 1);
        assert_ne!(text, SHIPPED_CONFIG, "{find}");
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        t.look();
        assert!(
            t.notice_text().starts_with(&format!("config: {what} = ")),
            "{bad}: {:?}",
            t.notice_text()
        );
        assert_eq!(t.app.config.font.size, 14.0, "{bad}");
        assert_eq!(t.app.config.font.line_height, 1.2, "{bad}");
        assert_eq!(t.app.config.sidebar.width, 230.0, "{bad}");
        assert_eq!(t.app.config.ui.font_size, 13.0, "{bad}");
        assert_eq!(
            t.app.mux.focused_pane().unwrap().terminal.cols(),
            cols,
            "{bad}: the window is as it was"
        );
        assert!(
            t.app.notices.waiting().is_empty(),
            "{bad}: nothing claims it was applied"
        );
    }
}

/// The UI has its own text size, apart from the terminal's: saved in
/// the config, the sidebar's rows and the page grow with it at once,
/// and the terminal's text does not change. Its font can be named,
/// and one that is not installed is refused.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn the_ui_font_follows_the_config_and_leaves_the_terminal_alone() {
    let scratch = Scratch::new("live-ui-font");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let entry = |t: &TestApp| t.app.renderer.as_ref().unwrap().sidebar_entry_height();
    let cell = |t: &TestApp| t.app.renderer.as_ref().unwrap().cell_metrics().height;
    let (was, cell_was) = (entry(&t), cell(&t));
    let save = |t: &mut TestApp, text: String| {
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        t.look();
    };

    save(
        &mut t,
        shipped_config_with("font_size = 13.0", "font_size = 19.5"),
    );
    assert_eq!(t.app.config.ui.font_size, 19.5);
    assert!(
        (entry(&t) / was - 1.5).abs() < 0.02,
        "{} from {was}",
        entry(&t)
    );
    assert_eq!(cell(&t), cell_was, "the terminal's text is its own size");
    // Clicks go by the new measure: the second entry is where the
    // renderer now says it is.
    t.app.new_tab();
    t.feed(1, PROMPT);
    assert_eq!(t.current_tab(), 1);
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    assert_eq!(t.current_tab(), 0);

    // A font by name; then one that is not there.
    save(
        &mut t,
        shipped_config_with("font_family = \"\"", "font_family = \"menlo\""),
    );
    assert_eq!(t.app.config.ui.font_family, "menlo");
    assert!((entry(&t) - was).abs() < 0.5, "the size went back");
    t.app.notices.drop_passing();
    save(
        &mut t,
        shipped_config_with("font_family = \"\"", "font_family = \"No Such Font\""),
    );
    assert!(
        t.notice_text().contains("no font named \"No Such Font\""),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(t.app.config.ui.font_family, "menlo", "kept");
}

/// A font that is not installed is refused when saved in the config
/// too, as it is on the settings page.
#[test]
fn a_saved_font_that_is_not_installed_is_refused() {
    let scratch = Scratch::new("live-nofont");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let before = t.app.config.font.family.clone();
    std::fs::write(
        scratch.dir().join("config.toml"),
        SHIPPED_CONFIG.replacen(
            &format!("family = \"{before}\""),
            "family = \"No Such Font\"",
            1,
        ),
    )
    .unwrap();
    t.look();
    assert_eq!(t.app.config.font.family, before);
    assert!(
        t.notice_text().contains("no font named \"No Such Font\""),
        "{:?}",
        t.notice_text()
    );
}

/// Each kind of live setting reaches the screen: line height changes
/// the rows, padding the columns, and the sidebar switch the sidebar.
#[test]
fn every_live_setting_reaches_the_screen_when_saved() {
    let scratch = Scratch::new("live-each");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let size = |t: &TestApp| {
        let terminal = &t.app.mux.focused_pane().unwrap().terminal;
        (terminal.cols(), terminal.rows())
    };
    let save = |t: &mut TestApp, find: &str, to: &str| {
        let text = TestApp::config_text(&scratch).replacen(find, to, 1);
        std::fs::write(scratch.dir().join("config.toml"), text).unwrap();
        t.look();
    };
    let (cols, rows) = size(&t);
    save(&mut t, "line_height = 1.2", "line_height = 2.25");
    assert!(size(&t).1 < rows, "taller rows, fewer of them");
    assert_eq!(size(&t).0, cols);

    save(
        &mut t,
        "padding_horizontal = 10",
        "padding_horizontal = 120",
    );
    assert!(size(&t).0 < cols, "more padding, fewer columns");

    let narrow = size(&t).0;
    save(&mut t, "visible = true", "visible = false");
    assert!(!t.app.sidebar_visible);
    assert!(size(&t).0 > narrow, "the sidebar's room goes to the pane");

    save(&mut t, "visible = false", "visible = true\n");
    save(&mut t, "rail = false", "rail = true");
    assert!(t.app.sidebar_rail, "the rail is a live setting too");
}

/// "Some changes wait for the next launch" is said for the save that
/// made such a change, not for every save after it.
#[test]
fn the_next_launch_notice_is_for_the_save_that_earned_it() {
    let scratch = Scratch::new("live-sticky");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let titled = SHIPPED_CONFIG.replacen("title = \"Flux", "title = \"Mine", 1);
    std::fs::write(scratch.dir().join("config.toml"), &titled).unwrap();
    t.look();
    assert!(
        t.notice_text().contains("next launch"),
        "{:?}",
        t.notice_text()
    );

    t.app.notices.drop_passing();
    std::fs::write(
        scratch.dir().join("config.toml"),
        titled.replacen("width = 230", "width = 300", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(
        t.notice_text(),
        "config applied",
        "this save changed a live setting only"
    );

    // The title put back to what Flux started with: nothing waits.
    t.app.notices.drop_passing();
    std::fs::write(
        scratch.dir().join("config.toml"),
        SHIPPED_CONFIG.replacen("width = 230", "width = 300", 1),
    )
    .unwrap();
    t.look();
    assert!(
        !t.notice() || !t.notice_text().contains("next launch"),
        "nothing waits, and Flux said something did"
    );
}

/// What a refused value gives way to is what the window is running
/// with, not what Flux ships with.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_refused_value_keeps_what_is_in_force() {
    let scratch = Scratch::new("live-keep");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    std::fs::write(
        &file,
        SHIPPED_CONFIG.replacen("size = 14.0", "size = 18.0", 1),
    )
    .unwrap();
    t.look();
    assert_eq!(t.app.font_size, 18.0);
    std::fs::write(&file, SHIPPED_CONFIG.replacen("size = 14.0", "size = 0", 1)).unwrap();
    t.look();
    assert_eq!(t.app.font_size, 18.0);
    assert_eq!(t.app.config.font.size, 18.0);
}

/// A sidebar hidden by a saved config while its rail was open comes
/// back as a closed rail.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the value checked is a setting as stored or a size laid out in whole pixels; close is not what is promised"
)]
fn a_rail_hidden_by_a_save_comes_back_closed() {
    let scratch = Scratch::new("live-rail");
    let Some(mut t) = TestApp::watching(&scratch) else {
        return;
    };
    let file = scratch.dir().join("config.toml");
    let railed = SHIPPED_CONFIG.replacen("rail = false", "rail = true", 1);
    std::fs::write(&file, &railed).unwrap();
    t.look();
    let rail = f64::from(t.app.sidebar_width_px());
    let (_, y) = t.sidebar_entry(0);
    t.move_to(rail * 0.5, y);
    t.settle_rail();
    assert!(t.app.rail.opening());
    std::fs::write(
        &file,
        railed.replacen("visible = true", "visible = false", 1),
    )
    .unwrap();
    t.look();
    assert!(!t.app.sidebar_visible);
    t.app.on_cursor_left();
    std::fs::write(&file, &railed).unwrap();
    t.look();
    t.settle_rail();
    assert!(t.app.sidebar_visible && t.app.sidebar_rail);
    assert_eq!(f64::from(t.app.sidebar_drawn_px(t.app.now())), rail);
}
