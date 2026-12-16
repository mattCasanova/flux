//! App startup — window + renderer + PTY + terminal wiring.
//!
//! Runs once on the first `resumed` event. Builds the wgpu surface via
//! `Renderer::new`, spawns the shell in a PTY with matching grid
//! dimensions, and installs the initial frame.

use flux_types::num;
use std::sync::Arc;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use flux_terminal::LocalDomain;
use flux_types::Color;

use super::{App, MIN_INPUT_BAR_ROWS};

impl App {
    pub(super) fn initialize(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<()> {
        #[cfg(target_os = "macos")]
        self.install_menu_bar();
        let window = self.open_window(event_loop)?;
        let renderer = self.create_renderer(&window)?;
        let grid = self.first_grid(&renderer);

        let shell = flux_shell::detect_shell();
        let integration = integrate_shell(shell.as_ref());
        // The local machine as the first (and, until v0.5, only)
        // domain; the ZDOTDIR bootstrap env applies to every pane it
        // spawns, so future tabs get shell integration for free.
        self.mux.add_domain(Box::new(LocalDomain::new(
            0,
            shell.binary().to_path_buf(),
            integration.env,
        )));

        log::info!("Renderer initialized");
        self.renderer = Some(renderer);
        self.window = Some(window);
        self.refuse_missing_ui_family();

        // The window and renderer stand, so a session can be claimed:
        // a launch that fails before this point must not touch it.
        self.open_session(&crate::platform::sessions_dir(), grid)?;

        if let Some(source_cmd) = &integration.source_cmd {
            // Fallback path (bash/fish): source the script in each
            // shell just started. Visible at startup — their invisible
            // bootstraps (--rcfile / vendor_conf.d) are future work.
            for (_, pane) in self.mux.all_panes_mut() {
                if pane.send(source_cmd.as_bytes()) {
                    log::info!("Shell integration injected into pane {}", pane.id);
                }
            }
        }

        self.report_theme_problems();
        self.update_display();
        self.update_input_display();
        self.request_redraw();

        Ok(())
    }

    /// Put up the menu bar. First of all: without it there is no
    /// Quit item. A failure is not fatal — every key still works,
    /// and closing the window still quits — but it is said.
    #[cfg(target_os = "macos")]
    fn install_menu_bar(&mut self) {
        match crate::menu::mac::install(&self.keymap, self.wake.clone()) {
            Ok((bar, actions)) => {
                self.menu_bar = Some(bar);
                self.menu_actions = Some(actions);
            }
            Err(e) => log::error!("no menu bar: {e:#}"),
        }
    }

    /// Open the window at the size and title the config gives, and
    /// note its size and scale in `self.screen`.
    fn open_window(&mut self, event_loop: &ActiveEventLoop) -> anyhow::Result<Arc<Window>> {
        #[cfg_attr(
            not(target_os = "macos"),
            expect(unused_mut, reason = "changed only on macOS, for the title bar")
        )]
        let mut window_attrs = Window::default_attributes()
            .with_title(&self.config.window.title)
            .with_inner_size(winit::dpi::LogicalSize::new(
                self.config.window.width,
                self.config.window.height,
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

        let window = Arc::new(event_loop.create_window(window_attrs)?);
        let inner_size = window.inner_size();
        self.screen = super::Screen {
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
        let scale_factor = self.screen.scale;
        let pad_x = self.config.window.padding_horizontal * scale_factor;
        let pad_y = self.config.window.padding_vertical * scale_factor;
        let metrics = renderer.cell_metrics();
        let sidebar_w = if self.config.sidebar.visible {
            self.config.sidebar.width * scale_factor
        } else {
            0.0
        };
        let titlebar_h = crate::app::TITLEBAR_LOGICAL_H * scale_factor;
        let usable_w = (num::f32_from_u32(self.screen.width) - pad_x * 2.0 - sidebar_w).max(0.0);
        let usable_h = (num::f32_from_u32(self.screen.height) - pad_y * 2.0 - titlebar_h).max(0.0);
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
            family: &self.config.font.family,
            size: self.font_size * self.screen.scale,
            line_height: self.config.font.line_height,
        };
        let mut renderer =
            flux_renderer::Renderer::new(window.clone(), font, self.default_glyph_style())?;
        self.configure_renderer(&mut renderer);
        Ok(renderer)
    }

    /// What fills the padding while a full-screen program runs
    /// (`[theme] alt_screen_background`).
    pub(super) fn alt_bg_policy(&self) -> flux_renderer::AltBgPolicy {
        match self.config.theme.alt_screen_background.as_deref() {
            None | Some("sync") => flux_renderer::AltBgPolicy::Sync,
            Some("theme") => flux_renderer::AltBgPolicy::Theme,
            Some(hex) => {
                if let Some(color) = Color::from_hex(hex) {
                    flux_renderer::AltBgPolicy::Fixed(color)
                } else {
                    log::warn!("invalid [theme] alt_screen_background {hex:?}; using \"sync\"");
                    flux_renderer::AltBgPolicy::Sync
                }
            }
        }
    }

    /// Install everything the config says about how things look:
    /// padding, theme, alt-screen padding policy, scrolled-back tint.
    /// `self.screen` must be set first — padding scales with it. Shared by
    /// the windowed renderer and the headless one tests build.
    pub(super) fn configure_renderer(&self, renderer: &mut flux_renderer::Renderer) {
        renderer.set_cursor(self.config.cursor.look(), self.cursor_on);
        renderer.set_ui_scale(self.ui_scale());
        // A name that is not installed leaves the font as it was;
        // `refuse_missing_ui_family` is what says so.
        renderer.set_ui_family(&self.config.ui.font_family);
        renderer.set_padding(
            self.config.window.padding_horizontal * self.screen.scale,
            self.config.window.padding_vertical * self.screen.scale,
        );
        renderer.set_clear_color(self.theme.background);
        renderer.set_ui_theme(self.theme.ui.clone());

        renderer.set_alt_bg_policy(self.alt_bg_policy());

        if let Some(hex) = &self.config.scrollback.scrolled_background {
            match Color::from_hex(hex) {
                Some(color) => renderer.set_scrolled_background(Some(color)),
                None => log::warn!("invalid [scrollback] scrolled_background {hex:?}"),
            }
        }
    }

    /// Default glyph style applied to cells with no BOLD/ITALIC flag —
    /// read from `[font] weight` and `[font] style` in the config file.
    fn default_glyph_style(&self) -> flux_renderer::GlyphStyle {
        let bold = self.config.font.weight.eq_ignore_ascii_case("bold");
        let italic = self.config.font.style.eq_ignore_ascii_case("italic");
        flux_renderer::GlyphStyle::from_flags(bold, italic)
    }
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
