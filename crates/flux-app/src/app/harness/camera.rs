//! The camera: a tour of the app's screens, saved as pictures when
//! `FLUX_SNAPSHOT_DIR` is set.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::keys::Action;

use super::test_app::{PROMPT, RUNNING, TestApp, finished};

impl TestApp {
    /// Draw the app as it stands and save it as `name`.png in `dir`.
    fn shoot(&mut self, dir: &std::path::Path, name: &str) {
        self.app.update_display();
        let path = dir.join(format!("{name}.png"));
        self.app
            .view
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
        camera.shoot_scrolled(name);
    }
}

/// Where the camera saves its pictures, and a folder of its own with
/// a few names in it for the shells to stand in.
struct Camera {
    dir: std::path::PathBuf,
    pub(super) cwd: std::path::PathBuf,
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
    /// on screen: the sixteen colors, a listing, a diff and a failed
    /// build in the theme's colors, two lines of the diff selected,
    /// text typed in the input box, and the sidebar with a second tab
    /// at work.
    fn shoot_theme(&self, name: &str) {
        let mut t = TestApp::themed(name).expect("a GPU is required");
        let colors = sixteen_colors();
        let commands: [(&str, &str, i32); 4] = [
            ("./colors", &colors, 0),
            ("ls", LISTING, 0),
            ("git diff", DIFF, 0),
            ("cargo build", BUILD_ERROR, 101),
        ];
        for (command, output, code) in commands {
            t.feed(0, format!("{command}\r\n").as_bytes());
            t.feed(0, RUNNING);
            t.feed(0, output.as_bytes());
            t.feed(0, &finished(code));
            t.feed(0, PROMPT);
        }
        t.act(Action::NewTab);
        t.feed(1, PROMPT);
        t.feed(1, RUNNING);
        t.feed(1, b"a program is running here\r\n");
        t.act(Action::PrevTab);
        t.type_text("echo typed in the input box");
        select_rows(&mut t, "-    println", "+    println");
        t.shoot(&self.dir, &format!("theme-{name}"));
        self.shoot_notice(&mut t, name);
        if name == "tokyo-night-neon" {
            scene_neon_overlays(&mut t, self);
        }
    }

    /// `theme-<name>-scrolled`: a built-in theme scrolled up a page
    /// into history, with `[scrollback] scrolled_background =
    /// "theme"`: the window's edge in the theme's own tint.
    fn shoot_scrolled(&self, name: &str) {
        let mut t = TestApp::bare_with(|config| {
            config.theme.name = Some(name.into());
            config.scrollback.scrolled_background = Some("theme".into());
        })
        .expect("a GPU is required");
        t.app.new_tab();
        t.feed(0, PROMPT);
        super::shared::fill_scrollback(&mut t, 0);
        t.act(Action::ScrollPageUp);
        t.shoot(&self.dir, &format!("theme-{name}-scrolled"));
    }

    /// `theme-<name>-notice`: the warning for closing the second tab
    /// while its program runs, in the theme's notice colors. A warning
    /// that names a tab follows you to the others, so it is taken down
    /// here, and the first tab is back as `shoot_theme` left it.
    fn shoot_notice(&self, t: &mut TestApp, name: &str) {
        t.act(Action::NextTab);
        t.act(Action::ClosePane);
        assert!(t.notice(), "closing a busy tab warns");
        t.shoot(&self.dir, &format!("theme-{name}-notice"));
        t.app.notices.drop_question();
        t.app.refresh_notice();
        t.act(Action::PrevTab);
        assert!(!t.notice(), "the warning is down");
    }
}

/// `ls` output as GNU ls colors it: folders bold blue, a program
/// bold green, a link bold cyan.
const LISTING: &str = "\x1b[1;34msrc\x1b[0m/  \x1b[1;34mtests\x1b[0m/  \
    \x1b[1;32mbuild.sh\x1b[0m*  \x1b[1;36mlatest\x1b[0m@  Cargo.toml  README.md\r\n";

/// `git diff` output as git colors it.
const DIFF: &str = "\x1b[1mdiff --git a/src/main.rs b/src/main.rs\x1b[0m\r\n\
    \x1b[36m@@ -1,3 +1,3 @@\x1b[0m\r\n\
    \x20fn main() {\r\n\
    \x1b[31m-    println!(\"hello\");\x1b[0m\r\n\
    \x1b[32m+    println!(\"hello, world\");\x1b[0m\r\n\
    \x20}\r\n";

/// A failed `cargo build` as cargo colors it.
const BUILD_ERROR: &str = "\x1b[1;31merror[E0425]\x1b[0m\x1b[1m: cannot find value `name` \
    in this scope\x1b[0m\r\n  \x1b[1;34m-->\x1b[0m src/main.rs:2:20\r\n";

/// Select the focused pane's output from the start of the row that
/// begins with `first` to the end of the one that begins with `last`,
/// as a drag across them would.
fn select_rows(t: &mut TestApp, first: &str, last: &str) {
    let terminal = &mut t.app.term.pane_mut().unwrap().terminal;
    let grid = terminal.grid_snapshot();
    let row_of = |start: &str| {
        (0..grid.rows)
            .find(|&row| {
                let text: String = (0..grid.cols)
                    .map(|col| grid.get(row, col).character)
                    .collect();
                text.starts_with(start)
            })
            .unwrap_or_else(|| panic!("no row on screen begins with {start:?}"))
    };
    let (top, bottom) = (row_of(first), row_of(last));
    let end = (0..grid.cols)
        .rev()
        .find(|&col| grid.get(bottom, col).character != ' ')
        .expect("the row was found by the text it begins with");
    terminal.start_selection(flux_terminal::state::SelectMode::Char, 0, top, false);
    terminal.update_selection(end, bottom, true);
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
    let set_off = t.app.now();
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
    t.click_section(1);
    t.click_setting(3, flux_renderer::RowPart::Control);
    t.rub_out(4);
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
    t.command_under_way();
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
    t.rub_out(80);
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
            .term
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
    t.app.prefs.config.ui.font_size = 17.0;
    t.app.apply_ui_font();
    t.shoot(&camera.dir, "app-ui-large");
    t.act(Action::OpenSettings);
    t.shoot(&camera.dir, "app-ui-large-settings");
    t.act(Action::CommandPalette);
    t.shoot(&camera.dir, "app-ui-large-palette");
    t.key(NamedKey::Escape);
    t.app.close_current_tab();
    t.app.prefs.config.ui.font_size = 13.0;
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
    let from = t.app.sidebar.sweep.from;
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
