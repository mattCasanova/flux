use std::collections::VecDeque;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use flux_git::Unread;
use flux_paneframe::{BranchTold, HiddenBytes};

use crate::branches::{BranchAsked, BranchRead, EngineBranches};
use crate::constants::BRANCHES_THREAD;
use crate::inbox::Messenger;
use crate::news::News;

// Reads branches on a thread of its own, one at a time, as a disk may
// take any time to say what is on it. A folder of a network that has
// gone can hold the thread up for ever: then no branch is read any more,
// and nothing else in Flux waits on it. So it is never joined.
#[derive(Debug)]
pub struct BranchWorker {
    questions: Arc<Questions>,
}

// What is yet to be looked up: for each pane its newest question and no
// other, so what waits is bounded however long the thread is held up.
#[derive(Debug, Default)]
struct Questions {
    waiting: Mutex<Waiting>,
    asked: Condvar,
}

#[derive(Debug, Default)]
struct Waiting {
    questions: VecDeque<BranchAsked>,
    // Nobody is left to ask, or to be told.
    closed: bool,
}

type Branch = Result<Option<Vec<u8>>, Unread>;

impl BranchWorker {
    // With no thread to be had there are no branches, which the log
    // says, and what is asked is asked of nobody.
    #[must_use]
    pub fn start(messenger: Messenger) -> Self {
        Self::reading_by(messenger, flux_git::branch)
    }

    fn reading_by<R>(messenger: Messenger, read: R) -> Self
    where
        R: Fn(&Path) -> Branch + Send + 'static,
    {
        let questions = Arc::new(Questions::default());
        let of_the_thread = Arc::clone(&questions);
        let started = thread::Builder::new()
            .name(BRANCHES_THREAD.to_owned())
            .spawn(move || work(&of_the_thread, &messenger, read));
        if let Err(error) = started {
            log::error!("no thread could be started to read branches, and none are shown: {error}");
        }
        Self { questions }
    }
}

impl EngineBranches for BranchWorker {
    fn ask(&mut self, asked: BranchAsked) {
        self.questions.put(asked);
    }
}

impl Drop for BranchWorker {
    fn drop(&mut self) {
        self.questions.close();
    }
}

// The lock is held to put a question in or take one out, and never while
// one is looked up. A panic with it held leaves branches unread from then
// on, and nothing else.
impl Questions {
    // A pane's newer question takes the place of the one it has waiting,
    // and so its turn.
    fn put(&self, asked: BranchAsked) {
        let Some(mut waiting) = whole(self.waiting.lock()) else {
            return;
        };
        let mut questions = waiting.questions.iter_mut();
        match questions.find(|older| older.pane == asked.pane) {
            Some(older) => *older = asked,
            None => waiting.questions.push_back(asked),
        }
        drop(waiting);
        self.asked.notify_one();
    }

    // Waits for one. None once closed, whatever waits.
    fn next(&self) -> Option<BranchAsked> {
        let waiting = whole(self.waiting.lock())?;
        let is_idle = |left: &mut Waiting| left.questions.is_empty() && !left.closed;
        let mut ready = whole(self.asked.wait_while(waiting, is_idle))?;
        if ready.closed {
            return None;
        }
        ready.questions.pop_front()
    }

    fn close(&self) {
        if let Some(mut waiting) = whole(self.waiting.lock()) {
            waiting.closed = true;
            drop(waiting);
            self.asked.notify_one();
        }
    }
}

fn whole<Guard>(locked: Result<Guard, PoisonError<Guard>>) -> Option<Guard> {
    if locked.is_err() {
        log::error!("a panic left the branches to look up half-changed: none are read any more");
    }
    locked.ok()
}

fn work<R>(questions: &Questions, messenger: &Messenger, read: R)
where
    R: Fn(&Path) -> Branch,
{
    // A file at fault is so at every prompt, so each fault is said once.
    // It names no folder: a second repository's would read the same.
    let mut said: Vec<Unread> = Vec::new();
    while let Some(asked) = questions.next() {
        let BranchAsked {
            pane,
            prompt,
            folder,
        } = asked;
        let path = Path::new(OsStr::from_bytes(folder.as_bytes()));
        let branch = read(path).unwrap_or_else(|unread| {
            if !said.contains(&unread) {
                log::warn!("{unread}: no branch is shown, and this is said once");
                said.push(unread);
            }
            None
        });
        messenger.tell(News::Branch(BranchRead {
            pane,
            told: BranchTold {
                prompt,
                folder,
                branch: branch.map(HiddenBytes::from),
            },
        }));
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use flux_blocks::{BlockId, Scrollback};
    use flux_git::{Unread, What, Why};
    use flux_math::{Rect, Size};
    use flux_mux::{Axis, Mux, PaneId};
    use flux_paneframe::HiddenBytes;
    use flux_testlog::{logged, logged_by};
    use log::Level;

    use super::{Branch, BranchWorker, Questions, work};
    use crate::branches::{BranchAsked, BranchRead, EngineBranches as _};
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

    fn prompts<const N: usize>() -> [BlockId; N] {
        let mut kept = Scrollback::new(1);
        [(); N].map(|()| {
            kept.start_prompt(0, None);
            let prompt = kept.newest_prompt().expect("just started").block;
            kept.start(&[], flux_blocks::CommandLine::NotKnown, None);
            prompt
        })
    }

    fn asked(pane: PaneId, prompt: BlockId, folder: &str) -> BranchAsked {
        BranchAsked {
            pane,
            prompt,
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

    fn told(inbox: &Inbox) -> Vec<(PaneId, BlockId, Option<String>)> {
        let read = |news| match news {
            News::Branch(BranchRead { pane, told }) => {
                let text =
                    |name: HiddenBytes| String::from_utf8_lossy(name.as_bytes()).into_owned();
                (pane, told.prompt, told.branch.map(text))
            }
            other => panic!("only branches are read: {other:?}"),
        };
        inbox.take().into_iter().map(read).collect()
    }

    // It says the folder it is at, and goes on when it is let.
    fn held_up() -> (
        impl Fn(&Path) -> Branch + Send + 'static,
        Receiver<PathBuf>,
        Sender<()>,
    ) {
        let (at, is_at) = channel();
        let (let_go, waits) = channel();
        let read = move |folder: &Path| {
            at.send(folder.to_path_buf()).expect("the test listens");
            waits.recv().expect("the test lets it go");
            let name = folder.to_string_lossy().into_owned().into_bytes();
            Ok(Some(name))
        };
        (read, is_at, let_go)
    }

    #[test]
    fn while_the_thread_is_held_up_each_pane_has_its_newest_question_waiting_and_no_other() {
        let [one, other] = two_panes();
        let [a, b, c, d] = prompts();
        let (inbox, messenger, woken) = inbox();
        let (read, is_at, let_go) = held_up();
        let mut worker = BranchWorker::reading_by(messenger, read);
        worker.ask(asked(one, a, "/a"));
        assert_eq!(is_at.recv_timeout(DEADLINE), Ok(PathBuf::from("/a")));
        worker.ask(asked(one, b, "/b"));
        worker.ask(asked(other, c, "/c"));
        worker.ask(asked(one, d, "/d"));
        for _ in 0..3_u8 {
            let_go.send(()).expect("the thread waits");
            assert_eq!(woken.recv_timeout(DEADLINE), Ok(()));
        }
        let name = |name: &str| Some(name.to_owned());
        assert_eq!(
            told(&inbox),
            [
                (one, a, name("/a")),
                (one, d, name("/d")),
                (other, c, name("/c"))
            ]
        );
        drop(worker);
        assert!(
            woken
                .recv_timeout(DEADLINE)
                .is_err_and(|error| { error == std::sync::mpsc::RecvTimeoutError::Disconnected }),
            "the thread ends with it"
        );
    }

    // The drop would wait for ever, were it to wait.
    #[test]
    fn dropping_it_waits_for_no_folder_and_asks_no_more() {
        let [one, other] = two_panes();
        let [a, b] = prompts();
        let (_inbox, messenger, _woken) = inbox();
        let (read, is_at, let_go) = held_up();
        let mut worker = BranchWorker::reading_by(messenger, read);
        worker.ask(asked(one, a, "/a"));
        assert_eq!(is_at.recv_timeout(DEADLINE), Ok(PathBuf::from("/a")));
        worker.ask(asked(other, b, "/b"));
        drop(worker);
        let_go.send(()).expect("the thread waits");
        assert!(is_at.recv_timeout(DEADLINE).is_err(), "it is at no other");
    }

    // Run on the test's thread, so its lines are caught.
    #[test]
    fn a_file_that_cannot_be_read_is_said_once_a_fault_and_is_no_branch() {
        let [one, _] = two_panes();
        let [a] = prompts();
        let (inbox, messenger, _woken) = inbox();
        let faults = [
            (What::Head, Why::TooBig),
            (What::Head, Why::TooBig),
            (What::DotGit, Why::NotGits),
        ];
        let questions = Questions::default();
        let left = std::cell::RefCell::new(faults.to_vec());
        questions.put(asked(one, a, "/SECRET"));
        let ((), lines) = logged(|| {
            work(&questions, &messenger, |_| {
                let (what, why) = left.borrow_mut().remove(0);
                if left.borrow().is_empty() {
                    questions.close();
                } else {
                    questions.put(asked(one, a, "/SECRET"));
                }
                Err(Unread { what, why })
            });
        });
        let line = |what, why| {
            (
                Level::Warn,
                format!(
                    "{}: no branch is shown, and this is said once",
                    Unread { what, why }
                ),
            )
        };
        assert_eq!(
            lines,
            [
                line(What::Head, Why::TooBig),
                line(What::DotGit, Why::NotGits)
            ]
        );
        assert_eq!(
            told(&inbox),
            [(one, a, None), (one, a, None), (one, a, None)]
        );
    }

    // The real thread, reading a repository made by hand.
    #[test]
    fn the_real_worker_reads_a_repositorys_branch_and_tells_the_engine() {
        let test = flux_testdir::Scratch::for_this_test(&[]);
        std::fs::create_dir_all(test.path().join(".git")).expect("a folder");
        std::fs::write(test.path().join(".git/HEAD"), "ref: refs/heads/main\n").expect("a file");
        let [one, other] = two_panes();
        let [a, b] = prompts();
        let (inbox, messenger, woken) = inbox();
        let (_ran, _lines) = logged_by(|| {
            let mut worker = BranchWorker::start(messenger);
            let repository = test.path().to_str().expect("text");
            for (pane, prompt, folder) in [(one, a, repository), (other, b, "/")] {
                worker.ask(asked(pane, prompt, folder));
                assert_eq!(woken.recv_timeout(DEADLINE), Ok(()));
            }
        });
        assert_eq!(
            told(&inbox),
            [(one, a, Some("main".to_owned())), (other, b, None)]
        );
    }
}
