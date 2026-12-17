//! `TestApp`: a whole `App` with no window, and the keys, mouse and
//! simple questions every area's tests use.

use std::sync::{Arc, Mutex};

use flux_input::CommandHistory;
use flux_terminal::pty::PtyEvent;
use flux_types::num;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::{App, KeyInput, Screen};
use crate::config::FluxConfig;
use crate::keys::{Action, Chord, KeySpec};

use super::shells::{Refuse, Shell, Shells};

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
pub(super) const PROMPT: &[u8] = b"\x1b]133;A\x1b\\$ \x1b]133;B\x1b\\";

pub(super) const RUNNING: &[u8] = b"\x1b]133;C\x1b\\";

pub(super) fn finished(code: i32) -> Vec<u8> {
    format!("\x1b]133;D;{code}\x1b\\").into_bytes()
}

pub(super) struct TestApp {
    pub(super) app: App,
    pub(super) shells: Arc<Mutex<Vec<Shell>>>,
    /// Set to make the fake domain turn spawns down.
    pub(super) refuse: Arc<Mutex<Refuse>>,
    /// Set to make the shells started from now on plain ones.
    pub(super) plain_shells: Arc<std::sync::atomic::AtomicBool>,
    /// Every text put on the clipboard, oldest first. It stands in
    /// for the system's: no test touches that one.
    pub(super) copied: Arc<Mutex<Vec<String>>>,
}

/// Stands in for the system clipboard: keeps every text put on it,
/// and holds the last.
struct Recorded(Arc<Mutex<Vec<String>>>);

/// No test reaches the real desktop. An opener a test did not stand
/// in for refuses and says so: the real one opened the user's own
/// config file in their editor each time a test ran `open_config`.
fn refuse_the_real_desktop(desktop: &mut crate::app::desktop::Desktop) {
    desktop.open_file = Arc::new(|path| {
        Err(std::io::Error::other(format!(
            "a test asked the real desktop to open {}",
            path.display()
        )))
    });
    desktop.opener = Arc::new(|what| {
        Err(std::io::Error::other(format!(
            "a test asked the real desktop to open {what:?}"
        )))
    });
}

impl crate::app::desktop::Board for Recorded {
    fn set_text(&mut self, text: String) -> bool {
        self.0.lock().unwrap().push(text);
        true
    }

    fn text(&mut self) -> crate::app::desktop::Read<String> {
        Ok(self.0.lock().unwrap().last().cloned())
    }

    fn files(&mut self) -> crate::app::desktop::Read<Vec<std::path::PathBuf>> {
        Ok(None)
    }

    fn has_picture(&mut self) -> bool {
        false
    }
}

impl TestApp {
    /// An app with one tab at an integrated shell prompt, 1600x1000
    /// at 2x. `None` (after printing why) when no GPU is available.
    pub(super) fn new() -> Option<Self> {
        let mut test = Self::bare()?;
        test.app.new_tab();
        assert_eq!(test.tabs(), 1, "first tab opened");
        test.feed(0, PROMPT);
        Some(test)
    }

    /// An app as it is at launch before any tab is opened.
    pub(super) fn bare() -> Option<Self> {
        Self::bare_with(|_| {})
    }

    /// As [`Self::new`], in the theme called `name`.
    pub(super) fn themed(name: &str) -> Option<Self> {
        let mut test = Self::bare_with(|config| config.theme.name = Some(name.into()))?;
        test.app.new_tab();
        test.feed(0, PROMPT);
        Some(test)
    }

    /// As [`Self::bare`], with the shipped config changed by `change`
    /// before the app is built from it.
    pub(super) fn bare_with(change: impl FnOnce(&mut FluxConfig)) -> Option<Self> {
        let mut config = FluxConfig::from_str_for_test(include_str!(
            "../../../../../resources/default-config.toml"
        ))
        .expect("the shipped default config parses");
        // No strip in a test app, so no older test's grid changes:
        // `harness/footer.rs` turns it on. A test that hands over a
        // whole config of its own (one an app follows) has what it says.
        config.footer.show = false;
        change(&mut config);
        let screen = Screen {
            width: 1600,
            height: 1000,
            scale: 2.0,
        };
        let font = flux_renderer::TerminalFont {
            family: &config.font.family,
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

        let git = super::fake_git::git_work(super::fake_git::no_git());
        let mut app = App::new(config, Arc::new(|| {}), CommandHistory::in_memory(100), git);
        app.view.screen = screen;
        app.configure_renderer(&mut renderer);
        app.view.renderer = Some(renderer);
        // As at launch, once the renderer stands.
        app.say_missing_terminal_family();

        let shells = Arc::new(Mutex::new(Vec::new()));
        let refuse = Arc::new(Mutex::new(Refuse::Nothing));
        let plain_shells = Arc::new(std::sync::atomic::AtomicBool::new(false));
        app.term.mux.add_domain(Box::new(Shells {
            spawned: shells.clone(),
            refuse: refuse.clone(),
            plain: plain_shells.clone(),
        }));
        let copied = Arc::new(Mutex::new(Vec::new()));
        app.desktop
            .stand_in_clipboard(Box::new(Recorded(copied.clone())));
        refuse_the_real_desktop(&mut app.desktop);
        Some(Self {
            app,
            shells,
            refuse,
            plain_shells,
            copied,
        })
    }

    /// Every text put on the clipboard so far, oldest first.
    pub(super) fn copied(&self) -> Vec<String> {
        self.copied.lock().unwrap().clone()
    }

    // ---- shells ----

    pub(super) fn shell(&self, index: usize) -> Shell {
        self.shells.lock().unwrap()[index].clone()
    }

    /// Everything written to shell `index` so far, as text.
    pub(super) fn written(&self, index: usize) -> String {
        String::from_utf8_lossy(&self.shell(index).written.lock().unwrap()).into_owned()
    }

    /// Shell `index` prints `bytes`; the app processes them.
    pub(super) fn feed(&mut self, index: usize, bytes: &[u8]) {
        self.shell(index)
            .pending
            .lock()
            .unwrap()
            .push(PtyEvent::Output(bytes.to_vec()));
        self.app.process_pty_output();
    }

    /// Shell `index` exits; the app notices.
    pub(super) fn exit(&mut self, index: usize) {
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
    pub(super) fn press(&mut self, logical: Key, text: Option<&str>) {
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

    pub(super) fn key(&mut self, named: NamedKey) {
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
    pub(super) fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let s = c.to_string();
            self.press(Key::Character(s.as_str().into()), Some(&s));
        }
    }

    /// Press a key with modifiers held. `key` is the unshifted key;
    /// Shift is applied to it as a US keyboard would, and Ctrl turns
    /// a letter's text into its control byte, as winit reports it.
    pub(super) fn chord(&mut self, mods: ModifiersState, key: Key) {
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
    pub(super) fn act(&mut self, action: Action) {
        let chord = self
            .app
            .prefs
            .keymap
            .chord_for(action)
            .unwrap_or_else(|| panic!("{action:?} has no chord"))
            .clone();
        self.press_chord(&chord);
    }

    /// Press `chord`, whatever it is bound to here, if anything.
    pub(super) fn press_chord(&mut self, chord: &Chord) {
        let logical = match chord.key {
            KeySpec::Char(c) => Key::Character(c.to_string().as_str().into()),
            KeySpec::Named(named) => Key::Named(named),
        };
        self.chord(chord.modifiers(), logical);
    }

    // ---- mouse ----

    pub(super) fn move_to(&mut self, x: f64, y: f64) {
        self.app.on_cursor_moved(PhysicalPosition::new(x, y));
    }

    pub(super) fn mouse_down(&mut self) {
        self.app
            .on_mouse_button(ElementState::Pressed, MouseButton::Left);
    }

    pub(super) fn mouse_up(&mut self) {
        self.app
            .on_mouse_button(ElementState::Released, MouseButton::Left);
    }

    pub(super) fn click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.mouse_down();
        self.mouse_up();
    }

    /// The middle of sidebar entry `index`, as drawn.
    pub(super) fn sidebar_entry(&self, index: usize) -> (f64, f64) {
        let row = self.sidebar_row(index);
        (
            f64::from(self.app.sidebar_width_px()) * 0.5,
            f64::from(row.y + row.height * 0.5),
        )
    }

    /// Where sidebar entry `index` is drawn.
    pub(super) fn sidebar_row(&self, index: usize) -> flux_types::Rect {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        renderer
            .sidebar_row_rect(index)
            .unwrap_or_else(|| panic!("sidebar entry {index} is not drawn"))
    }

    /// The middle of sidebar entry `index`'s close button. The pointer
    /// goes to the entry first: only the hovered entry shows one.
    pub(super) fn sidebar_close(&mut self, index: usize) -> (f64, f64) {
        let (x, y) = self.sidebar_entry(index);
        self.move_to(x, y);
        self.sidebar_close_shown(index)
            .unwrap_or_else(|| panic!("sidebar entry {index} shows no close button"))
    }

    /// The middle of sidebar entry `index`'s close button, if it is
    /// drawn: found by asking the renderer, a pixel at a time along
    /// the entry's middle, where its close button is.
    pub(super) fn sidebar_close_shown(&self, index: usize) -> Option<(f64, f64)> {
        let (_, y) = self.sidebar_entry(index);
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let on = |x: u32| {
            let hit = renderer.sidebar_hit(num::f32_from_u32(x), num::f32_from_f64(y));
            hit == flux_renderer::SidebarHit::Close(index)
        };
        let first = (0..self.app.view.screen.width).find(|x| on(*x))?;
        let end = (first..self.app.view.screen.width)
            .find(|x| !on(*x))
            .unwrap();
        Some((f64::from(first + end) * 0.5, y))
    }

    /// Somewhere in the middle of the focused pane's output.
    pub(super) fn in_pane(&self) -> (f64, f64) {
        let viewport = self.app.term.mux.focused_pane().unwrap().viewport;
        (
            f64::from(viewport.x + viewport.width * 0.5),
            f64::from(viewport.y + viewport.height * 0.3),
        )
    }

    // ---- what to look at ----

    pub(super) fn tabs(&self) -> usize {
        self.app.term.mux.tabs.len()
    }

    pub(super) fn current_tab(&self) -> usize {
        self.app.term.mux.current_tab
    }

    pub(super) fn panes(&self) -> usize {
        self.app.term.mux.focused_tab().unwrap().root.panes().len()
    }

    /// The focused pane's input box.
    pub(super) fn input(&self) -> String {
        self.app.term.input_ref().unwrap().buffer().to_string()
    }

    pub(super) fn cursor(&self) -> usize {
        self.app.term.input_ref().unwrap().cursor()
    }

    pub(super) fn overlay(&self) -> bool {
        self.app.overlays.modal_open()
    }
}
