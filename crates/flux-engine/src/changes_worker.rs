use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use flux_git::{Git, Totals, Unasked};
use flux_lookup::Questions;
use flux_paneframe::ChangesTold;

use crate::changes::{ChangesAsked, ChangesRead, EngineChanges, changed};
use crate::constants::CHANGES_THREAD;
use crate::inbox::Messenger;
use crate::news::News;

// Asks git on a thread of its own, one folder at a time: a call of git's
// takes as long as its repository is big, up to its limit, and the thread
// that draws waits on none of it. It is never joined: a git that hangs is
// stopped at its limit, and nothing else in Flux waits on this thread.
#[derive(Debug)]
pub struct ChangesWorker {
    questions: Arc<Questions<ChangesAsked>>,
}

type Changes = Result<Option<Totals>, Unasked>;

impl ChangesWorker {
    // With no thread to be had nothing is counted, which the log says,
    // and what is asked is asked of nobody.
    #[must_use]
    pub fn start(messenger: Messenger, git: Git) -> Self {
        Self::asking_by(messenger, move |folder| git.changes(folder))
    }

    fn asking_by<A>(messenger: Messenger, ask: A) -> Self
    where
        A: Fn(&Path) -> Changes + Send + 'static,
    {
        let questions = Arc::new(Questions::default());
        let of_the_thread = Arc::clone(&questions);
        let started = thread::Builder::new()
            .name(CHANGES_THREAD.to_owned())
            .spawn(move || work(&of_the_thread, &messenger, ask));
        if let Err(error) = started {
            log::error!(
                "no thread could be started to ask git what is changed, and no count is shown: {error}"
            );
        }
        Self { questions }
    }
}

impl EngineChanges for ChangesWorker {
    fn ask(&mut self, asked: ChangesAsked) {
        put(&self.questions, asked);
    }
}

impl Drop for ChangesWorker {
    fn drop(&mut self) {
        // Nobody is left to be told.
        self.questions.close(|_| false);
    }
}

// A pane's newer question takes the place of the one it has waiting, and so
// its turn: for each pane there is its newest and no other.
fn put(questions: &Questions<ChangesAsked>, asked: ChangesAsked) {
    questions.change(
        |waiting| match waiting.iter_mut().find(|older| older.pane == asked.pane) {
            Some(older) => *older = asked,
            None => waiting.push_back(asked),
        },
    );
}

fn work<A>(questions: &Questions<ChangesAsked>, messenger: &Messenger, ask: A)
where
    A: Fn(&Path) -> Changes,
{
    // What is at fault is so at every prompt, so each fault is said once.
    // It names no folder, and holds nothing git printed.
    let mut said: Vec<Unasked> = Vec::new();
    while let Some(ChangesAsked {
        pane,
        prompt,
        folder,
    }) = questions.next()
    {
        let path = Path::new(OsStr::from_bytes(folder.as_bytes()));
        let changes = ask(path).unwrap_or_else(|unasked| {
            if !said.contains(&unasked) {
                log::warn!(
                    "{}: no count of what is changed is shown, and this is said once",
                    flux_log::chain(&unasked)
                );
                said.push(unasked);
            }
            None
        });
        messenger.tell(News::Changes(ChangesRead {
            pane,
            told: ChangesTold {
                prompt,
                folder,
                changes: changes.map(changed),
            },
        }));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::Duration;

    use flux_blocks::Scrollback;
    use flux_git::{Asked, Totals, Unasked};
    use flux_lookup::Questions;
    use flux_math::{Rect, Size};
    use flux_mux::{Axis, Mux, PaneId};
    use flux_testlog::logged;
    use log::Level;

    use super::{Changes, ChangesWorker, put, work};
    use crate::changes::{ChangesAsked, ChangesRead, EngineChanges as _};
    use crate::inbox::{Inbox, Messenger};
    use crate::news::News;
    use crate::wake::Wake;

    // Only a thread that never comes waits this long.
    const DEADLINE: Duration = Duration::from_secs(20);

    fn two_panes() -> [PaneId; 2] {
        let mut mux = Mux::new(None);
        let room = Rect::new(0.0, 0.0, 1000.0, 600.0);
        mux.split(Axis::Across, room, Size::new(0.0, 0.0))
            .unwrap_or_else(|error| panic!("{error}"));
        let panes = mux.tabs()[0].pane_ids();
        [panes[0], panes[1]]
    }

    // Of one prompt: whose it is, is whoever hears the answer's to say.
    fn asked(pane: PaneId, folder: &str) -> ChangesAsked {
        let mut kept = Scrollback::new(10);
        kept.start_prompt(0, None);
        ChangesAsked {
            pane,
            prompt: kept.newest_prompt().expect("just started").block,
            folder: folder.as_bytes().to_vec().into(),
        }
    }

    // An inbox whose wake is heard on a channel.
    fn inbox() -> (Inbox, Messenger, Receiver<()>) {
        let (wake, woken) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _nobody_waits = wake.send(());
        }));
        (inbox, messenger, woken)
    }

    fn files(files: usize) -> Totals {
        Totals {
            files,
            ..Totals::default()
        }
    }

    fn told(inbox: &Inbox) -> Vec<(PaneId, String, Option<usize>)> {
        let read = |news| match news {
            News::Changes(ChangesRead { pane, told }) => {
                let folder = String::from_utf8_lossy(told.folder.as_bytes()).into_owned();
                (pane, folder, told.changes.map(|changes| changes.files))
            }
            other => panic!("only changes are told: {other:?}"),
        };
        inbox.take().into_iter().map(read).collect()
    }

    // It says the folder it is at, and goes on when it is let: with as
    // many files changed as the folder's name is long.
    fn held_up() -> (
        impl Fn(&Path) -> Changes + Send + 'static,
        Receiver<PathBuf>,
        Sender<()>,
    ) {
        let (at, is_at) = channel();
        let (let_go, waits) = channel();
        let ask = move |folder: &Path| {
            at.send(folder.to_path_buf()).expect("the test listens");
            waits.recv().expect("the test lets it go");
            Ok(Some(files(folder.as_os_str().len())))
        };
        (ask, is_at, let_go)
    }

    #[test]
    fn while_git_is_waited_for_each_pane_has_its_newest_question_waiting_and_no_other() {
        let [one, other] = two_panes();
        let (inbox, messenger, woken) = inbox();
        let (ask, is_at, let_go) = held_up();
        let mut worker = ChangesWorker::asking_by(messenger, ask);
        worker.ask(asked(one, "/a"));
        assert_eq!(is_at.recv_timeout(DEADLINE), Ok(PathBuf::from("/a")));
        worker.ask(asked(one, "/bb"));
        worker.ask(asked(other, "/ccc"));
        worker.ask(asked(one, "/dddd"));
        for _ in 0..3_u8 {
            let_go.send(()).expect("the thread waits");
            assert_eq!(woken.recv_timeout(DEADLINE), Ok(()));
        }
        assert_eq!(
            told(&inbox),
            [
                (one, "/a".to_owned(), Some(2)),
                (one, "/dddd".to_owned(), Some(5)),
                (other, "/ccc".to_owned(), Some(4)),
            ]
        );
        drop(worker);
        let ended = woken.recv_timeout(DEADLINE);
        assert_eq!(
            ended,
            Err(RecvTimeoutError::Disconnected),
            "the thread ends"
        );
    }

    // The drop would wait for ever, were it to wait.
    #[test]
    fn dropping_it_waits_for_no_git_and_asks_no_more() {
        let [one, other] = two_panes();
        let (_inbox, messenger, _woken) = inbox();
        let (ask, is_at, let_go) = held_up();
        let mut worker = ChangesWorker::asking_by(messenger, ask);
        worker.ask(asked(one, "/a"));
        assert_eq!(is_at.recv_timeout(DEADLINE), Ok(PathBuf::from("/a")));
        worker.ask(asked(other, "/b"));
        drop(worker);
        let_go.send(()).expect("the thread waits");
        assert!(is_at.recv_timeout(DEADLINE).is_err(), "it is at no other");
    }

    // Run on the test's thread, so its lines are caught.
    #[test]
    fn a_git_that_gave_no_answer_is_said_once_a_fault_and_is_no_count() {
        let [one, _] = two_panes();
        let (inbox, messenger, _woken) = inbox();
        let timed_out = Unasked::TimedOut {
            what: Asked::Status,
            limit: Duration::from_secs(5),
        };
        let left = RefCell::new(vec![timed_out, timed_out, Unasked::NoGit]);
        let questions = Questions::default();
        put(&questions, asked(one, "/SECRET"));
        let ((), lines) = logged(|| {
            work(&questions, &messenger, |_| {
                let fault = left.borrow_mut().remove(0);
                if left.borrow().is_empty() {
                    questions.close(|_| false);
                } else {
                    put(&questions, asked(one, "/SECRET"));
                }
                Err(fault)
            });
        });
        let said = "no count of what is changed is shown, and this is said once";
        assert_eq!(
            lines,
            [
                (
                    Level::Warn,
                    format!("git status took longer than 5s and was stopped: {said}")
                ),
                (
                    Level::Warn,
                    format!("git is not installed: no program of its name was found: {said}")
                ),
            ]
        );
        assert!(lines.iter().all(|(_, line)| !line.contains("SECRET")));
        let counts: Vec<_> = told(&inbox)
            .into_iter()
            .map(|(_, _, count)| count)
            .collect();
        assert_eq!(counts, [None, None, None]);
    }
}
