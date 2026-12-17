//! Flux — a modern, GPU-accelerated terminal with command blocks.
//!
//! "Where we're going, we don't need Electron."

mod app;
// The changes column's model; the app shows it in the next piece.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        unused_imports,
        reason = "the changes column's model is built before the app shows it"
    )
)]
mod cards;
mod config;
mod input_color;
mod key_bytes;
mod keys;
mod logging;
// The plan is the same everywhere and tested everywhere; only macOS
// has a menu bar to build from it.
#[cfg_attr(
    all(not(target_os = "macos"), not(test)),
    expect(
        dead_code,
        reason = "only macOS has a menu bar to build from the plan; elsewhere only the tests use it"
    )
)]
mod menu;
mod notices;
mod palette;
mod platform;
mod rail;
mod settings;
mod theme;
mod theme_picker;
mod watch;

use anyhow::Result;
use app::App;
use flux_input::CommandHistory;
use winit::event_loop::EventLoop;

// The tab and pane model lives in its own crate so that it cannot
// come to depend on the window or the renderer.
use flux_mux as mux;

/// Say which Flux this is on the terminal it was started from.
#[expect(
    clippy::print_stdout,
    reason = "the version line is the program's own output: `--version` is read by installers and scripts"
)]
fn print_version_line() {
    println!("{}", version_line());
}

fn main() -> Result<()> {
    // `--version` / `-V` prints and exits before ANY init — installers
    // and scripts probe it; without this the probe launched a window
    // (dogfood 08-23, found by the install.sh end-to-end test).
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        print_version_line();
        return Ok(());
    }

    // Before anything is read or written: there must be somewhere of
    // the user's own to keep it.
    platform::require_dirs()?;

    // Logging + panic hook first, so every subsequent failure leaves a
    // trail in ~/.local/state/flux/.
    logging::init()?;
    platform::ensure_layout();

    let config = config::FluxConfig::load()?;
    log::info!(
        "Config: {} {}pt {}",
        config.font.family,
        config.font.size,
        config.font.weight
    );

    let shell = flux_shell::detect_shell();
    log::info!("Shell: {} ({})", shell.name(), shell.binary().display());

    let history_path = platform::history_file();
    let mut shell_history = shell.history();
    let ran = shell_history.read_if_changed().unwrap_or_default();
    log::info!(
        "Loaded {} entries from shell history {}",
        ran.len(),
        shell_history.path().display()
    );
    let history = CommandHistory::load(history_path, 10_000, ran);

    print_version_line();

    let mut event_loop = EventLoop::builder();
    // Flux installs its own menu bar; winit's stand-in would only be
    // replaced.
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        event_loop.with_default_menu(false);
    }
    let event_loop = event_loop.build()?;
    // PTY reader threads wake the loop through this. A failed send
    // means the loop is gone — the app is exiting — so there is
    // nothing left to wake.
    let proxy = event_loop.create_proxy();
    let wake: flux_work::Wake = std::sync::Arc::new(move || {
        if proxy.send_event(()).is_err() {
            log::debug!("no wake sent: the event loop has closed");
        }
    });
    // git is asked on two workers, which wake the loop as the shells do.
    let workers = std::num::NonZeroUsize::MIN.saturating_add(1);
    let pool = flux_work::Pool::new(workers, std::sync::Arc::clone(&wake))?;
    let git = app::GitWork::new(flux_git::Git::default(), std::sync::Arc::new(pool));
    let mut app = App::new(config, wake, history, git);
    app.typing.shell_history = Some(shell_history);
    app.term.shell = Some(shell);
    app.prefs
        .use_themes(theme::Themes::with_dir(platform::themes_dir()));
    let now = app.now();
    app.prefs.watch_config(platform::config_file(), now);
    event_loop.run_app(&mut app)?;

    Ok(())
}

/// The banner: version + build SHA, self-identifying binaries.
fn version_line() -> String {
    format!(
        "Flux v{} ({}) — 1.21 gigawatts",
        env!("CARGO_PKG_VERSION"),
        option_env!("FLUX_GIT_SHA").unwrap_or("no-git")
    )
}
