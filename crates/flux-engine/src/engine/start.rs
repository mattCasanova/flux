use std::path::{Path, PathBuf};
use std::sync::Arc;

use flux_clipboard::Clipboard;
use flux_config::Config;
use flux_git::Git;
use flux_keys::{Keyboard, Keymap};
use flux_lookup::{HistoryFiles, HistoryWorker};
use flux_mux::{Layout, PaneId};
use flux_renderer::Renderer;
use flux_window::{StartError, Waker, Window};

use super::{Engine, handed};
use crate::branch_worker::BranchWorker;
use crate::changes_worker::ChangesWorker;
use crate::completion;
use crate::handed::Handed;
use crate::inbox::{Inbox, Messenger};
use crate::live::{FaceNamed, PaneRules};
use crate::marked_shells::MarkedShells;
use crate::news::News;
use crate::parts::{self, Clock, EngineRenderer, EngineWindow, Parts, SystemClock};
use crate::paths;
use crate::router::{Router, StateStart, WindowShape};
use crate::saved::Saved;
use crate::session_start;
use crate::settings;
use crate::settings_watch::SettingsWatch;
use crate::shell_sessions::{ShellSessions, ShellToStart};
use crate::terminal_font;
use crate::wake::Wake;

// What was read before the window opened, for the engine to start on
// (`Settled::read`, in `run.rs`). `folder` is the settings folder, if
// anything names one, and `home` the person's.
#[derive(Debug)]
pub struct Settled {
    pub(crate) config: Config,
    pub(crate) keymap: Keymap,
    pub(crate) keyboard: Keyboard,
    pub(crate) folder: Option<PathBuf>,
    pub(crate) home: Option<PathBuf>,
    pub(crate) shell: ShellToStart,
    pub(crate) marks: Option<MarkedShells>,
    pub(crate) history: HistoryFiles,
    pub(crate) git: Git,
    // Flux's state folder, which the tabs it closed with are kept under.
    pub(crate) state: PathBuf,
}

fn history_worker(files: HistoryFiles, messenger: Messenger) -> HistoryWorker {
    HistoryWorker::start(files, move |found| messenger.tell(News::History(found)))
}

fn wake_of(messenger: &Messenger, pane: PaneId) -> Wake {
    let messenger = messenger.clone();
    Wake::new(move || messenger.tell(News::Shell(pane)))
}

// Each pane's shell is handed a wake of its own, which says which pane
// it is.
fn shells(
    (shell, marks): (ShellToStart, Option<MarkedShells>),
    home: Option<PathBuf>,
    messenger: Messenger,
) -> ShellSessions {
    ShellSessions::new(shell, home, marks, move |pane| wake_of(&messenger, pane))
}

// With the tabs Flux closed with, or one new tab.
fn opened(start: StateStart, tabs: Option<&Layout>, handed: Handed<'_>) -> Router {
    match tabs {
        Some(tabs) => Router::with_tabs(start, tabs, handed),
        None => Router::new(start, handed),
    }
}

impl Engine<Window, Renderer, SystemClock> {
    pub(crate) fn start(
        window: Window,
        waker: Waker,
        settled: Settled,
    ) -> Result<Self, StartError> {
        let renderer = parts::renderer(&window, &settled.config)?;
        let parts = Parts {
            window,
            renderer,
            clock: SystemClock,
        };
        start_on(parts, Wake::new(move || waker.wake()), settled)
    }
}

// All of a start that needs no real window: the files read and watched,
// the threads started, the tabs Flux closed with. Any window and any
// renderer, so that a test runs a start whole. `wake` wakes whoever
// calls the engine, when a thread has something to tell it.
pub fn start_on<W, R, C>(
    parts: Parts<W, R, C>,
    wake: Wake,
    settled: Settled,
) -> Result<Engine<W, R, C>, StartError>
where
    W: EngineWindow,
    R: EngineRenderer,
    C: Clock,
{
    let Settled {
        config,
        keymap,
        keyboard,
        folder,
        home,
        shell,
        marks,
        history,
        git,
        state,
    } = settled;
    let (config, folder) = (&config, folder.as_deref());
    let (window, renderer, clock) = (&parts.window, &parts.renderer, &parts.clock);
    let theme = settings::theme(&settings::themes(folder), config.theme.name.as_deref())?;
    // After all that can stop a start.
    let session = session_start::found(config.session.restore, &state);
    let camera = FaceNamed::of(config).camera();
    // Whatever a thread has to tell the engine wakes the window's
    // loop, and the thread never knows there is a window. A
    // `Wake` is `Clone`: what starts a thread is handed one made
    // here.
    let (inbox, messenger) = Inbox::new(wake);
    let shells = shells((shell, marks), home.clone(), messenger.clone());
    let start = StateStart {
        window: WindowShape {
            size: camera.size(window.size()),
            buttons_width: window.buttons_width(),
        },
        keymap,
        keyboard,
        home,
        theme,
        theme_named: config.theme.name.clone(),
        sidebar: config.sidebar,
        padding: config.window.padding,
        terminal: terminal_font::style(config),
        face: FaceNamed::of(config),
        scrollback_lines: terminal_font::scrollback_lines(config),
        rules: PaneRules::of(config),
        footer: config.footer,
        keeps_tabs: config.session.restore,
        settings_file: folder.map(flux_config::file_in),
        shells: Box::new(shells),
        // Made and not yet opened: the system is asked for
        // its clipboard at the first paste.
        clipboard: Box::new(Clipboard::new()),
        branches: Box::new(BranchWorker::start(messenger.clone())),
        changes: Box::new(ChangesWorker::start(messenger.clone(), git)),
        completions: Box::new(completion::worker(messenger.clone())),
        paths: Box::new(paths::worker(messenger.clone())),
        history: Box::new(history_worker(history, messenger.clone())),
    };
    let lens = camera.lens(renderer);
    let handed = handed(&lens, renderer, clock, clock.now());
    let router = opened(start, session.tabs.as_ref(), handed);
    let saved = Saved::new(settings::file_to_save_in(folder, messenger.clone()), config);
    let mut engine = Engine::new(parts, router, saved, inbox);
    engine.keep_tabs_with(session.kept(&messenger));
    Ok(told_of_its_files(engine, folder, messenger))
}

// What the settings page offers and what is watched from the start: the
// fonts the renderer read, the themes' files, and the settings folder.
fn told_of_its_files<W, R, C>(
    mut engine: Engine<W, R, C>,
    folder: Option<&Path>,
    messenger: Messenger,
) -> Engine<W, R, C>
where
    W: EngineWindow,
    R: EngineRenderer,
    C: Clock,
{
    messenger.tell(News::Fonts(Arc::new(engine.renderer.families())));
    engine.write_themes_with(settings::theme_files(folder, messenger.clone()));
    engine.watch = folder.map_or_else(SettingsWatch::none, |folder| {
        SettingsWatch::start(folder, messenger)
    });
    engine
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use flux_lookup::HistoryFiles;
    use flux_mux::{Mux, PaneId, Tab};
    use flux_testdir::Scratch;

    use super::{history_worker, wake_of};
    use crate::inbox::Inbox;
    use crate::news::News;
    use crate::wake::Wake;

    // Only a thread that never comes waits this long.
    const NEVER_WOKEN: Duration = Duration::from_secs(20);

    // Two panes of one mux, as only a mux makes a pane's id.
    fn two_panes() -> (PaneId, PaneId) {
        let mut mux = Mux::new(None);
        let first = mux.current_tab().map(Tab::focus);
        mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        let second = mux.current_tab().map(Tab::focus);
        first
            .zip(second)
            .unwrap_or_else(|| panic!("a mux with no tab in front"))
    }

    #[test]
    fn a_shells_wake_puts_news_of_its_own_pane_in_the_inbox_and_wakes_the_loop() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&wakes);
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        let (first, second) = two_panes();
        let of_the_first = wake_of(&messenger, first);
        let of_the_second = wake_of(&messenger, second);
        assert!(inbox.take().is_empty(), "a wake made is no wake sent");

        of_the_second.wake();
        of_the_first.wake();
        of_the_second.wake();
        let panes: Vec<Option<PaneId>> = inbox
            .take()
            .iter()
            .map(|news| match news {
                News::Shell(pane) => Some(*pane),
                News::Saved(_)
                | News::NotSaved(_)
                | News::Branch(_)
                | News::Changes(_)
                | News::History(_)
                | News::Completion(_)
                | News::Paths(_)
                | News::Detail(_)
                | News::Settings(_)
                | News::Themes(_)
                | News::Fonts(_)
                | News::Colored(_)
                | News::Tabs(_) => None,
            })
            .collect();
        // The second said so twice and is told of once: one take gives
        // all a shell has.
        assert_eq!(panes, [Some(second), Some(first)]);
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            3,
            "the loop is woken for each"
        );
    }

    // The real thread, over a file made by hand.
    #[test]
    fn what_the_history_worker_reads_is_news_in_the_inbox_and_wakes_the_loop() {
        let data = Scratch::for_this_test(&[("history", ": 1:0;ls\n")]);
        let (woke, wakes) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _still_waiting = woke.send(());
        }));
        let files = HistoryFiles {
            folder: Some(data.path().to_path_buf()),
            shells: None,
        };
        let _worker = history_worker(files, messenger);
        assert_eq!(wakes.recv_timeout(NEVER_WOKEN), Ok(()));
        assert!(matches!(inbox.take()[..], [News::History(_)]));
    }
}
