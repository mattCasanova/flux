use std::fmt;
use std::path::{Path, PathBuf};

use flux_math::{RowsUp, TerminalSize};
use flux_mux::PaneId;
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold, Latest, NoClear, Picking,
    Selecting,
};
use flux_shell::{Known, Launch, LineKeys, launch};
use flux_shellsession::{
    COLORTERM, ShellSession, StartError, TERM, TERM_PROGRAM, TERM_PROGRAM_VERSION,
};
use flux_terminal::TerminalSetup;

use crate::marked_shells::{MarkedShells, SignedStart};
use crate::shell::{EngineShell, MakeShell, NoShell, Sent, ShellStart, Signs};
use crate::wake::Wake;

// Which shell every pane starts. It is worked out once, where Flux
// starts, and handed on: nothing here reads the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellToStart {
    pub program: PathBuf,
    pub login: bool,
}

// Makes each pane a real shell: a shell session, started in the
// pane's folder, with a wake of the pane's own, so that whoever is
// woken knows which pane to take from.
pub struct ShellSessions {
    shell: ShellToStart,
    home: Option<PathBuf>,
    // None where Flux has no script for the shell.
    marks: Option<MarkedShells>,
    wakes: Box<dyn Fn(PaneId) -> Wake>,
}

impl ShellSessions {
    pub fn new<W>(
        shell: ShellToStart,
        home: Option<PathBuf>,
        marks: Option<MarkedShells>,
        wakes: W,
    ) -> Self
    where
        W: Fn(PaneId) -> Wake + 'static,
    {
        Self {
            shell,
            home,
            marks,
            wakes: Box::new(wakes),
        }
    }

    // What the terminal says it is is no choice of anyone's: it is
    // what the session's screen answers a program that asks.
    //
    // The launch, and what its terminal is made with: a shell that
    // signs its marks and the terminal that reads them are handed
    // one nonce, and a plain one's terminal none.
    fn ready(
        &self,
        folder: Option<&Path>,
        marks: Option<&SignedStart<'_>>,
        setup: &TerminalSetup,
    ) -> Result<(Launch, TerminalSetup), NoShell> {
        let known = Known {
            program: &self.shell.program,
            login: self.shell.login,
            folder,
            term: TERM,
            colorterm: COLORTERM,
            term_program: TERM_PROGRAM,
            term_program_version: TERM_PROGRAM_VERSION,
            marks: None,
        };
        let setup = setup.clone();
        match marks {
            Some(marks) => marks.ready(known, setup),
            None => launch(known).map(|launch| (launch, setup)),
        }
        .map_err(NoShell::new)
    }

    // The old Flux's rule: a shell whose folder is gone starts in the
    // home folder, sooner than not at all, and the log says so. So does
    // one whose folder may not be entered; and one with no home folder
    // to start in starts where Flux itself is, so a folder is never why
    // a pane has no shell. Which folder it was is a person's, and is in
    // no line of the log.
    //
    // `starter` is what starts a session from a launch: a test
    // hands in one that opens no PTY. The nonce is made once: a try
    // that was refused started no shell that could have seen it.
    fn start<T, S>(
        &self,
        folder: Option<&Path>,
        setup: &TerminalSetup,
        mut starter: S,
    ) -> Result<T, NoShell>
    where
        S: FnMut(&Launch, TerminalSetup) -> Result<T, StartError>,
    {
        let marks = self.marks.as_ref().and_then(MarkedShells::for_one_shell);
        let home = self.home.as_deref();
        let mut at = folder;
        loop {
            let (launch, its_setup) = self.ready(at, marks.as_ref(), setup)?;
            let session = starter(&launch, its_setup);
            if at.is_none() || !matches!(session, Err(StartError::NoFolder(_))) {
                return session.map_err(NoShell::new);
            }
            at = home.filter(|home| at != Some(*home));
            let instead = at.map_or("where Flux itself is", |_| "in the home folder");
            log::warn!(
                "a pane's folder is gone, or may not be entered: its shell starts {instead}"
            );
        }
    }
}

impl MakeShell for ShellSessions {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        let wake = (self.wakes)(start.pane);
        // Each try is a session of its own, so each is handed a
        // wake of its own: a second try comes only where the folder
        // is gone.
        let session = self.start(start.folder, start.setup, |launch, setup| {
            let wake = wake.clone();
            ShellSession::start(launch, start.size, setup, move || wake.wake())
        })?;
        Ok(Box::new(session))
    }
}

impl fmt::Debug for ShellSessions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShellSessions")
            .field("shell", &self.shell)
            .field("home", &self.home)
            .finish_non_exhaustive()
    }
}

// A session is what the engine asks of a shell as it is, but for
// one thing: a new size its shell could not be told. The screen has
// that size all the same and the pane goes on drawing, so it is
// said here, whole, and nowhere else.
impl EngineShell for ShellSession {
    fn resize(&mut self, size: TerminalSize) {
        if let Err(error) = Self::resize(self, size) {
            log::error!("{}", flux_log::chain(&error));
        }
    }

    fn show(&mut self, shown: bool) {
        Self::show(self, shown);
    }

    fn latest(&mut self) -> Latest {
        Self::latest(self)
    }

    fn branch_is(&mut self, told: BranchTold) {
        Self::branch_is(self, told);
    }

    fn changes_are(&mut self, told: ChangesTold) {
        Self::changes_are(self, told);
    }

    fn send(&mut self, bytes: Vec<u8>) -> Sent {
        match Self::send(self, bytes) {
            flux_shellsession::Sent::Taken => Sent::Taken,
            flux_shellsession::Sent::Refused => Sent::Refused,
        }
    }

    fn line_keys(&self) -> LineKeys {
        Self::line_keys(self)
    }

    fn scroll(&mut self, by: RowsUp) {
        Self::scroll(self, by);
    }

    fn rest(&mut self) {
        Self::rest(self);
    }

    fn select(&mut self, what: Selecting) {
        Self::select(self, what);
    }

    fn selected_text(&self) -> Option<String> {
        Self::selected_text(self)
    }

    fn block_offers(&self, prompt: BlockId) -> Option<BlockOffers> {
        Self::block_offers(self, prompt)
    }

    fn block_text(&self, prompt: BlockId, part: BlockPart) -> Option<BlockText> {
        Self::block_text(self, prompt, part)
    }

    fn pick(&mut self, what: Picking) {
        Self::pick(self, what);
    }

    fn last_ended_block(&self) -> Option<BlockId> {
        Self::last_ended_block(self)
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        Self::clear(self)
    }

    fn signs(&self) -> Signs {
        Signs {
            reads: self.reads(),
            reads_keys: self.reads_keys(),
            asks_for_a_line: self.asks_for_a_line(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::error::Error as _;
    use std::ffi::OsString;
    use std::io;
    use std::path::{Path, PathBuf};

    use flux_math::GridSize;
    use flux_shell::Launch;
    use flux_shellsession::StartError;
    use flux_terminal::{Terminal, TerminalSetup};
    use flux_testlog::logged;
    use flux_testscene::default_theme;
    use log::Level;

    use super::{ShellSessions, ShellToStart};
    use crate::marked_shells::MarkedShells;
    use crate::marked_shells::tests::MadeUp;
    use crate::shell::NoShell;
    use crate::wake::Wake;

    const HOME: &str = "/made/up/home";
    const FOLDER: &str = "/made/up/home/src";

    fn sessions(login: bool, home: Option<&str>) -> ShellSessions {
        let shell = ShellToStart {
            program: PathBuf::from("/made/up/bin/zsh"),
            login,
        };
        ShellSessions::new(shell, home.map(PathBuf::from), None, |_| Wake::new(|| {}))
    }

    fn setup() -> TerminalSetup {
        TerminalSetup::new(default_theme().palette())
    }

    fn value_of(launch: &Launch, wanted: &str) -> Option<OsString> {
        launch
            .set
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.clone())
    }

    fn pairs(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect()
    }

    // What each start was asked to start in, and what it then gave.
    fn started(
        sessions: &ShellSessions,
        folder: Option<&str>,
        gone: &[&str],
    ) -> (Result<Option<PathBuf>, NoShell>, Vec<Option<PathBuf>>) {
        let asked = RefCell::new(Vec::new());
        let result = sessions.start(folder.map(Path::new), &setup(), |launch: &Launch, _| {
            let said = launch.folder.as_ref().map(OsString::from);
            assert_eq!(value_of(launch, "PWD"), said, "at each try");
            asked.borrow_mut().push(launch.folder.clone());
            match &launch.folder {
                Some(asked_for) if gone.iter().any(|gone| asked_for == Path::new(gone)) => {
                    Err(StartError::NoFolder(asked_for.clone()))
                }
                started_in => Ok(started_in.clone()),
            }
        });
        (result, asked.into_inner())
    }

    #[test]
    fn a_panes_shell_is_the_one_handed_in_started_in_the_panes_folder() {
        let (launch, _) = sessions(true, Some(HOME))
            .ready(Some(Path::new(FOLDER)), None, &setup())
            .expect("a shell with a name");
        assert_eq!(launch.program, PathBuf::from("/made/up/bin/zsh"));
        assert_eq!(launch.arg0, Some(OsString::from("-zsh")), "a login shell");
        assert_eq!(launch.arguments, Vec::<OsString>::new());
        assert_eq!(launch.folder, Some(PathBuf::from(FOLDER)));
        assert_eq!(
            launch.set,
            pairs(&[
                ("TERM", "xterm-256color"),
                ("COLORTERM", "truecolor"),
                ("TERM_PROGRAM", "Flux"),
                ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION")),
                ("SHELL", "/made/up/bin/zsh"),
                ("PWD", FOLDER)
            ]),
            "what the session's screen says it is, its shell, and where that is"
        );
        let (plain, _) = sessions(false, Some(HOME))
            .ready(None, None, &setup())
            .expect("a shell with a name");
        assert_eq!(plain.arg0, None, "not a login shell");
        assert_eq!(plain.folder, None);
    }

    #[test]
    fn a_shell_whose_folder_is_there_is_started_once_and_nothing_is_said() {
        let ((result, asked), lines) =
            logged(|| started(&sessions(true, Some(HOME)), Some(FOLDER), &[]));
        assert_eq!(result.ok(), Some(Some(PathBuf::from(FOLDER))));
        assert_eq!(asked, [Some(PathBuf::from(FOLDER))]);
        assert_eq!(lines, []);
    }

    #[test]
    fn a_shell_whose_folder_is_gone_starts_in_the_home_folder_and_the_log_says_so() {
        let ((result, asked), lines) =
            logged(|| started(&sessions(true, Some(HOME)), Some(FOLDER), &[FOLDER]));
        assert_eq!(result.ok(), Some(Some(PathBuf::from(HOME))));
        assert_eq!(
            asked,
            [FOLDER, HOME].map(|folder| Some(PathBuf::from(folder)))
        );
        assert_eq!(
            lines,
            [(
                Level::Warn,
                "a pane's folder is gone, or may not be entered: its shell starts in the home folder"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn with_no_folder_left_a_shell_starts_where_flux_is_and_no_line_names_one() {
        for (home, folder, gone, tries) in [
            (Some(HOME), FOLDER, &[FOLDER, HOME][..], 3),
            (Some(HOME), HOME, &[HOME], 2),
            (None, FOLDER, &[FOLDER], 2),
        ] {
            let ((result, asked), lines) =
                logged(|| started(&sessions(true, home), Some(folder), gone));
            assert_eq!(result.ok(), Some(None));
            assert_eq!(asked.len(), tries, "{asked:?}: none is tried twice");
            assert_eq!(asked.last(), Some(&None));
            assert_eq!(lines.len(), tries - 1);
            let last = "a pane's folder is gone, or may not be entered: its shell starts where Flux itself is";
            assert_eq!(lines.last(), Some(&(Level::Warn, last.to_owned())));
            assert!(!format!("{lines:?}").contains("made"), "{lines:?}");
        }
    }

    // Only a folder's own fault is tried again: no PTY left would
    // be none left in the home folder too.
    #[test]
    fn a_start_that_fails_for_any_other_reason_is_not_tried_again() {
        let tries = RefCell::new(0_u8);
        let result: Result<(), NoShell> =
            sessions(true, Some(HOME)).start(Some(Path::new(FOLDER)), &setup(), |_, _| {
                *tries.borrow_mut() += 1_u8;
                Err(StartError::NoThread(io::Error::other("no more threads")))
            });
        let error = result.expect_err("no thread");
        assert_eq!(tries.into_inner(), 1_u8);
        assert_eq!(
            flux_log::chain(&error),
            "no shell could be started: no thread could be started for the shell: no more threads"
        );
        assert!(error.source().is_some());
    }

    #[test]
    fn a_shell_with_no_name_to_log_in_under_is_not_started_at_all() {
        let nameless = ShellSessions::new(
            ShellToStart {
                program: PathBuf::from("/"),
                login: true,
            },
            None,
            None,
            |_| Wake::new(|| {}),
        );
        let (result, asked) = started(&nameless, Some(FOLDER), &[]);
        assert_eq!(
            result.map_err(|error| flux_log::chain(&error)),
            Err(
                "no shell could be started: \"/\" names no program to start as a login shell"
                    .to_owned()
            )
        );
        assert_eq!(asked, []);
    }

    // Each start's nonce, as the shell is handed it and as its
    // terminal has it: a mark signed with the first is read by a
    // terminal made of the second.
    fn nonces_met(launch: &Launch, setup: TerminalSetup) -> Option<OsString> {
        let nonce = value_of(launch, "FLUX_NONCE")?;
        let so_far = format!("133;A;flux={};", nonce.display());
        let mark = format!("\x1b]{so_far}{}\x07", so_far.len());
        let grid = GridSize {
            columns: 20,
            rows: 3,
        };
        let mut terminal = Terminal::new(grid, setup);
        let (_, lines) = logged(|| terminal.feed(mark.as_bytes()));
        let read = lines
            .iter()
            .any(|(level, line)| *level == Level::Debug && line.ends_with(": PromptStart"));
        assert!(read, "{lines:?}");
        Some(nonce)
    }

    fn marked(program: &str, supplies: &MadeUp) -> ShellSessions {
        let shell = ShellToStart {
            program: PathBuf::from(program),
            login: true,
        };
        let marks = MarkedShells::with(
            &shell.program,
            Path::new("/made/up/shell"),
            None,
            Box::new(supplies.clone()),
        );
        ShellSessions::new(shell, Some(PathBuf::from(HOME)), marks, |_| {
            Wake::new(|| {})
        })
    }

    #[test]
    fn a_shell_and_its_terminal_are_started_with_one_nonce_and_the_next_shell_with_another() {
        let sessions = marked("/bin/zsh", &MadeUp::default());
        let nonces: Vec<Option<OsString>> = (0_u8..2)
            .map(|_| {
                let met = sessions.start(Some(Path::new(FOLDER)), &setup(), |launch, setup| {
                    Ok(nonces_met(launch, setup))
                });
                met.expect("it starts")
            })
            .collect();
        assert!(nonces.iter().all(Option::is_some), "{nonces:?}");
        assert_ne!(nonces[0], nonces[1]);
    }

    #[test]
    fn a_shell_that_starts_at_home_has_one_nonce_with_its_terminal_too() {
        let sessions = marked("/bin/zsh", &MadeUp::default());
        let met = sessions.start(Some(Path::new(FOLDER)), &setup(), |launch, setup| {
            let nonce = nonces_met(launch, setup);
            match &launch.folder {
                Some(folder) if folder == Path::new(HOME) => Ok(nonce),
                folder => Err(StartError::NoFolder(folder.clone().unwrap_or_default())),
            }
        });
        assert!(met.expect("it starts at home").is_some());
    }

    #[test]
    fn a_shell_with_no_script_is_started_as_with_no_marks_and_its_terminal_reads_none() {
        let sessions = marked("/bin/sh", &MadeUp::default());
        let with_none =
            ShellSessions::new(sessions.shell.clone(), None, None, |_| Wake::new(|| {}));
        let started = |from: &ShellSessions| {
            from.start(None, &setup(), |launch, setup| Ok((launch.clone(), setup)))
                .expect("it starts")
        };
        assert_eq!(started(&sessions), started(&with_none));
        assert_eq!(started(&sessions).1, setup());
    }

    // What every pane starts is read once, where Flux starts.
    #[test]
    fn the_maker_reads_no_environment() {
        let source = include_str!("shell_sessions.rs");
        let shipped = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert!(!shipped.contains("env::"), "it reads the environment");
    }
}
