//! App startup — window + renderer + PTY + terminal wiring.
//!
//! Runs once on the first `resumed` event. Builds the wgpu surface via
//! `Renderer::new`, spawns the shell in a PTY with matching grid
//! dimensions, and installs the initial frame.

use flux_types::num;
use std::sync::Arc;

use anyhow::Context;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use flux_terminal::LocalDomain;

use super::{App, MIN_INPUT_BAR_ROWS};

impl App {
    pub(super) fn initialize(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        #[cfg(target_os = "macos")]
        self.install_menu_bar();
        let window = self.open_window(event_loop)?;
        let renderer = self.create_renderer(&window)?;
        let grid = self.first_grid(&renderer);

        // The shell `main` chose. It is not chosen again here: one
        // choice, one warning if `SHELL` could not be used.
        let shell = self.term.shell.take().context(
            "the window was opened with no shell chosen; `main` chooses it before the event loop runs",
        )?;
        let login = self.prefs.config.shell.login().here();
        let (domain, source_cmd) = local_domain(shell.as_ref(), login);
        self.term.mux.add_domain(Box::new(domain));

        log::info!("Renderer initialized");
        self.view.renderer = Some(renderer);
        self.view.window = Some(window);
        self.say_missing_terminal_family();
        self.refuse_missing_ui_family();

        // The window and renderer stand, so a session can be claimed:
        // a launch that fails before this point must not touch it.
        self.open_session(&crate::platform::sessions_dir(), grid)?;

        if let Some(source_cmd) = &source_cmd {
            self.source_integration(source_cmd);
        }

        self.report_theme_problems();
        self.report_retired_keys();
        self.update_display();
        self.update_input_display();
        self.view.request_redraw();

        Ok(())
    }

    /// The fallback path (bash/fish): source the integration script
    /// in each shell just started. Visible at startup: their
    /// invisible bootstraps (`--rcfile`, `vendor_conf.d`) are future
    /// work. It goes as Flux's own line, not the user's keys, so it
    /// costs the first command no line. Where the rc has sourced the
    /// script already, the shell reads this line with the hooks live:
    /// the scripts give it no start and no end, so no block takes a
    /// line sent before it is read.
    pub(super) fn source_integration(&mut self, source_cmd: &str) {
        let now = self.now();
        for (_, pane) in self.term.mux.all_panes_mut() {
            if pane.send_setup(source_cmd.as_bytes(), now) {
                log::info!("Shell integration injected into pane {}", pane.id);
            }
        }
    }

    /// Put up the menu bar. First of all: without it there is no
    /// Quit item. A failure is not fatal — every key still works,
    /// and closing the window still quits — but it is said.
    #[cfg(target_os = "macos")]
    fn install_menu_bar(&mut self) {
        match crate::menu::mac::install(&self.prefs.keymap, self.term.wake.clone()) {
            Ok((bar, actions)) => {
                self.menu.bar = Some(bar);
                self.menu.actions = Some(actions);
            }
            Err(e) => log::error!("no menu bar: {e:#}"),
        }
    }

    /// Open the window at the size and title the config gives, hand
    /// it to the accessibility adapter, show it, and note its size
    /// and scale in `self.view.screen`.
    fn open_window(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<Arc<Window>> {
        #[cfg_attr(
            not(target_os = "macos"),
            expect(unused_mut, reason = "changed only on macOS, for the title bar")
        )]
        let mut window_attrs = Window::default_attributes()
            .with_visible(!self.access.enabled())
            .with_title(&self.prefs.config.window.title)
            .with_inner_size(winit::dpi::LogicalSize::new(
                self.prefs.config.window.width,
                self.prefs.config.window.height,
            ));
        // Unified chrome (Warp-style): transparent native titlebar with
        // full-size content — Flux paints its own strip under the
        // traffic lights and puts persistent buttons there.
        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::WindowAttributesExtMacOS;
            window_attrs = window_attrs
                .with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true);
        }

        // Made hidden, given to the accessibility adapter, then shown,
        // with nothing between: AccessKit panics on a window already
        // on screen, as it must take the view before macOS first asks
        // it anything. With `[accessibility] enabled = false` the
        // window was made shown and nothing is attached. (A test
        // reads these lines: see below.)
        let window = Arc::new(event_loop.create_window(window_attrs)?);
        if self
            .access
            .attach(event_loop, &window, self.term.wake.clone())
        {
            window.set_visible(true);
        }
        let inner_size = window.inner_size();
        self.view.screen = super::Screen {
            width: inner_size.width,
            height: inner_size.height,
            scale: num::f32_from_f64(window.scale_factor()),
        };
        Ok(window)
    }

    /// How many columns and rows the first pane has: what is left of
    /// the window after its padding, the sidebar, the title bar, and
    /// the `MIN_INPUT_BAR_ROWS` rows kept at the bottom for the
    /// input bar.
    fn first_grid(&self, renderer: &flux_renderer::Renderer) -> (usize, usize) {
        let scale_factor = self.view.screen.scale;
        let pad_x = self.prefs.config.window.padding_horizontal * scale_factor;
        let pad_y = self.prefs.config.window.padding_vertical * scale_factor;
        let metrics = renderer.cell_metrics();
        let sidebar_w = if self.prefs.config.sidebar.visible {
            self.prefs.config.sidebar.width * scale_factor
        } else {
            0.0
        };
        let titlebar_h = crate::app::TITLEBAR_LOGICAL_H * scale_factor;
        let usable_w =
            (num::f32_from_u32(self.view.screen.width) - pad_x * 2.0 - sidebar_w).max(0.0);
        let usable_h =
            (num::f32_from_u32(self.view.screen.height) - pad_y * 2.0 - titlebar_h).max(0.0);
        let cols = num::usize_from_f32(usable_w / metrics.width);
        let total_rows = num::usize_from_f32(usable_h / metrics.height);
        let rows = total_rows.saturating_sub(MIN_INPUT_BAR_ROWS);
        log::info!(
            "Grid: {cols}x{rows} (padding {pad_x}x{pad_y}, chrome {MIN_INPUT_BAR_ROWS} rows)"
        );
        (cols, rows)
    }

    /// Write the ZDOTDIR bootstrap directory: a `.zshenv` that restores
    /// the user's real ZDOTDIR, chains their own `.zshenv`, and sources
    /// the integration script — all before the first prompt, invisibly.
    fn write_zsh_bootstrap(script_path: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
        let dir = crate::platform::shell_integration_dir().join("zsh");
        std::fs::create_dir_all(&dir)?;
        let content = flux_shell::integration::ZSH_BOOTSTRAP_TEMPLATE.replace(
            "__FLUX_INTEGRATION_PATH__",
            &script_path.display().to_string(),
        );
        std::fs::write(dir.join(".zshenv"), content)?;
        Ok(dir)
    }

    fn create_renderer(&self, window: &Arc<Window>) -> anyhow::Result<flux_renderer::Renderer> {
        let font = flux_renderer::TerminalFont {
            family: &self.prefs.config.font.family,
            size: self.view.font_size * self.view.screen.scale,
            line_height: self.prefs.config.font.line_height,
        };
        let mut renderer =
            flux_renderer::Renderer::new(window.clone(), font, self.prefs.default_glyph_style())?;
        self.configure_renderer(&mut renderer);
        Ok(renderer)
    }

    /// Install everything the config says about how things look:
    /// padding, theme, alt-screen padding policy, scrolled-back tint.
    /// `self.view.screen` must be set first — padding scales with it. Shared by
    /// the windowed renderer and the headless one tests build.
    pub(super) fn configure_renderer(&self, renderer: &mut flux_renderer::Renderer) {
        renderer.set_cursor(
            super::cursor::style(&self.prefs.config.cursor),
            self.view.cursor_on,
        );
        renderer.set_ui_scale(self.ui_scale());
        // A name that is not installed leaves the font as it was;
        // `refuse_missing_ui_family` is what says so.
        renderer.set_ui_family(&self.prefs.config.ui.font_family);
        renderer.set_padding(
            self.prefs.config.window.padding_horizontal * self.view.screen.scale,
            self.prefs.config.window.padding_vertical * self.view.screen.scale,
        );
        self.prefs.show_colors(renderer);
        renderer.set_alt_bg_policy(self.prefs.alt_bg_policy());
    }
}

/// The local machine as the first (and, until v0.5, only) domain,
/// running `shell` in every pane, and the line to type into each
/// new shell where the environment cannot load Flux's integration.
///
/// The ZDOTDIR bootstrap is in the domain's environment, so every
/// pane it starts gets shell integration. A shell Flux has no script
/// for marks no prompt: its panes are plain terminals. `login`
/// starts the shell, of either kind, as a login shell.
fn local_domain(shell: &dyn flux_shell::Shell, login: bool) -> (LocalDomain, Option<String>) {
    let integration = integrate_shell(shell);
    let plain = shell.integration_script().is_empty();
    let domain = LocalDomain::new(0, shell.binary().to_path_buf(), integration.env)
        .with_plain_shell(plain)
        .with_login_shell(login);
    log::info!(
        "Panes run {} as {}",
        shell.binary().display(),
        if login {
            "a login shell"
        } else {
            "a shell that is not a login shell"
        }
    );
    (domain, integration.source_cmd)
}

/// How the shell is told of Flux: what goes in its environment, and
/// a line to type into it where the environment cannot do it.
struct ShellIntegration {
    env: Vec<(String, String)>,
    source_cmd: Option<String>,
}

/// Set up shell integration, invisibly where the shell supports it:
/// zsh gets a ZDOTDIR bootstrap (nothing typed, nothing echoed at
/// startup); bash/fish get the script sourced through the PTY.
fn integrate_shell(shell: &dyn flux_shell::Shell) -> ShellIntegration {
    let script_path = write_integration_script(shell);
    let mut env: Vec<(String, String)> = Vec::new();
    let mut inject_via_pty = script_path.is_some();
    if shell.name() == "zsh"
        && let Some(script) = &script_path
    {
        match App::write_zsh_bootstrap(script) {
            Ok(zdotdir) => {
                if let Ok(orig) = std::env::var("ZDOTDIR") {
                    env.push(("FLUX_ORIG_ZDOTDIR".into(), orig));
                }
                env.push(("ZDOTDIR".into(), zdotdir.display().to_string()));
                inject_via_pty = false;
                log::info!(
                    "zsh integration via ZDOTDIR bootstrap: {}",
                    zdotdir.display()
                );
            }
            Err(e) => {
                log::warn!("ZDOTDIR bootstrap failed, falling back to injection: {e}");
            }
        }
    }
    let source_cmd = script_path
        .as_ref()
        .filter(|_| inject_via_pty)
        .map(|script| format!("source '{}'\n", script.display()));
    ShellIntegration { env, source_cmd }
}

/// Write the shell's integration script to disk. None when the shell
/// has none, or it could not be written.
fn write_integration_script(shell: &dyn flux_shell::Shell) -> Option<std::path::PathBuf> {
    let integration = shell.integration_script();
    if integration.is_empty() {
        return None;
    }
    let script_dir = crate::platform::shell_integration_dir();
    let path = script_dir.join(format!("flux-integration.{}", shell.name()));
    match std::fs::write(&path, integration) {
        Ok(()) => Some(path),
        Err(e) => {
            log::warn!("Failed to write integration script: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use flux_terminal::Domain;

    /// A shell Flux has no script for, as `flux_shell` hands one on.
    struct Dash;

    impl flux_shell::Shell for Dash {
        fn binary(&self) -> &Path {
            Path::new("/bin/dash")
        }
        fn name(&self) -> &'static str {
            "dash"
        }
        fn history(&self) -> flux_shell::history::HistoryFile {
            flux_shell::history::HistoryFile::new("/no/such/file".into(), flux_shell::history::bash)
        }
        fn integration_script(&self) -> &'static str {
            ""
        }
        fn injection_method(&self) -> Option<flux_shell::InjectionMethod> {
            None
        }
        fn rc_files(&self) -> Vec<PathBuf> {
            Vec::new()
        }
    }

    /// The domain is made for the shell it is handed, whatever
    /// `SHELL` says: a plain one here, with nothing to type into it,
    /// and nothing chosen or warned of on the way.
    #[test]
    fn the_domain_runs_the_shell_it_is_handed() {
        let ((domain, typed), log) = flux_testlog::logged(|| super::local_domain(&Dash, false));
        assert!(!domain.shell_marks_prompts());
        assert_eq!(typed, None);
        assert!(
            format!("{domain:?}").contains("\"/bin/dash\""),
            "{domain:?}"
        );
        assert_eq!(flux_testlog::at(&log, log::Level::Warn), Vec::<&str>::new());
    }

    /// The domain starts its shell as a login shell when told to,
    /// a plain shell too, and the log says which it is.
    #[test]
    fn the_domain_is_told_whether_its_shell_is_a_login_shell() {
        for (login, said) in [
            (true, "Panes run /bin/dash as a login shell"),
            (
                false,
                "Panes run /bin/dash as a shell that is not a login shell",
            ),
        ] {
            let ((domain, _), log) = flux_testlog::logged(|| super::local_domain(&Dash, login));
            let field = format!("login_shell: {login}");
            assert!(format!("{domain:?}").contains(&field), "{domain:?}");
            assert_eq!(flux_testlog::at(&log, log::Level::Info), [said]);
        }
    }

    /// Every `.rs` file under `dir`, with its text.
    fn sources(dir: &Path, found: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                found.push((path, text));
            }
        }
    }

    /// The shell is chosen once at launch, in `main`, and handed on:
    /// a second choice is a second warning in the log for the same
    /// `SHELL`, and a second answer if the two ever differ. So the
    /// call is written once in the app, and not here.
    #[test]
    fn the_shell_is_chosen_in_one_place() {
        // (Put together here, so this file does not hold the call.)
        let call = ["detect", "shell("].join("_");
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &mut files);
        let mut calls: Vec<(PathBuf, usize)> = files
            .iter()
            .map(|(path, text)| (path.clone(), text.matches(&call).count()))
            .filter(|(_, count)| *count > 0)
            .collect();
        calls.sort();
        assert_eq!(calls, [(src.join("main.rs"), 1)]);
    }

    /// The window is made hidden, given to the accessibility adapter,
    /// then shown, in that order and with nothing between: AccessKit
    /// panics on a window already on screen, and no test makes a real
    /// window to see it. So this reads the lines that do it. (With
    /// accessibility off it is made shown, and nothing attached.)
    #[test]
    fn the_window_is_shown_only_once_the_adapter_has_it() {
        let squeeze = |text: &str| -> String { text.split_whitespace().collect() };
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app/initialize.rs");
        let text = squeeze(&std::fs::read_to_string(file).unwrap());
        let body = text.get(text.find("fnopen_window(").unwrap()..).unwrap();
        let steps = [
            ".with_visible(!self.access.enabled())",
            "let window = Arc::new(event_loop.create_window(window_attrs)?);",
            "if self.access.attach(event_loop, &window, self.term.wake.clone()) {",
            "window.set_visible(true);",
        ];
        let places: Vec<(usize, usize)> = steps
            .iter()
            .map(|step| {
                let step = squeeze(step);
                let at = body.find(&step).unwrap_or_else(|| panic!("{step} is gone"));
                (at, at + step.len())
            })
            .collect();
        for (pair, steps) in places.windows(2).zip(steps.windows(2)) {
            assert!(
                pair[0].1 <= pair[1].0,
                "{} comes after {}",
                steps[0],
                steps[1]
            );
        }
        for (pair, steps) in places[1..].windows(2).zip(steps[1..].windows(2)) {
            let between = body.get(pair[0].1..pair[1].0).unwrap();
            assert!(
                between.is_empty(),
                "{between:?} is between {} and {}",
                steps[0],
                steps[1]
            );
        }
    }
}
