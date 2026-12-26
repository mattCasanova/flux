use std::fmt;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use flux_complete::{Candidate, Found, Kind, Look};
use flux_git::Unread;
use flux_lookup::{Listing, LookupWorker, Unlisted, list};
use flux_mux::PaneId;

use crate::inbox::Messenger;
use crate::news::News;

// Who looks up what a word in a pane's box may be completed to, a folder's
// entries or a repository's branches, met at a trait as the clipboard is, so
// a test asks no disk. It is asked and never waits: what it finds comes later,
// as news. The same question again is one with the first. `now` is the moment
// it is asked.
pub trait EngineCompletions: fmt::Debug {
    fn look_up(&mut self, asked: CompletionAsked, now: Instant);
}

impl EngineCompletions for LookupWorker<CompletionAsked> {
    fn look_up(&mut self, asked: CompletionAsked, now: Instant) {
        self.ask(asked, now);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionAsked {
    pub pane: PaneId,
    // Which of that pane's Tabs.
    pub number: u64,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionFound {
    pub asked: CompletionAsked,
    // None where there was nothing to be had.
    pub found: Option<Found>,
}

pub(crate) fn worker(messenger: Messenger) -> LookupWorker<CompletionAsked> {
    let said = SaidOnce::default();
    LookupWorker::start(move |asked: CompletionAsked| {
        let found = look_up(&asked.look).unwrap_or_else(|fault| {
            said.say(fault);
            None
        });
        messenger.tell(News::Completion(CompletionFound { asked, found }));
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
enum Fault {
    #[error("{0}")]
    Folder(Unlisted),
    #[error("{0}")]
    Repository(Unread),
}

// Each fault once, whichever thread comes on it. It names no folder: a second
// one's would read the same.
#[derive(Default)]
struct SaidOnce(Mutex<Vec<Fault>>);

impl SaidOnce {
    fn say(&self, fault: Fault) {
        // After a panic with it held each is said every time, and none is lost.
        let is_new = self.0.lock().map_or_else(
            |poisoned: PoisonError<_>| {
                log::error!("which faults were said is not known any more: {poisoned}");
                true
            },
            |mut said| {
                let is_new = !said.contains(&fault);
                if is_new {
                    said.push(fault);
                }
                is_new
            },
        );
        if is_new {
            log::warn!("a word in a box is not completed: {fault} (said once)");
        }
    }
}

fn look_up(look: &Look) -> Result<Option<Found>, Fault> {
    match look {
        Look::Folder(folder) => match list(folder) {
            Ok(Listing { found, left_out }) => {
                if left_out > 0 {
                    log::debug!("{left_out} names in a folder cannot be typed, and are left out");
                }
                Ok(Some(found))
            }
            // A word that names no folder is no fault of anything.
            Err(why @ (Unlisted::Gone | Unlisted::NotAFolder)) => {
                log::debug!("a word in a box is not completed: {why}");
                Ok(None)
            }
            Err(why @ Unlisted::System(_)) => Err(Fault::Folder(why)),
        },
        Look::Branches(folder) => {
            let all = flux_git::branches(folder).map_err(Fault::Repository)?;
            Ok(all.map(|all| {
                let those = all.branches.iter().filter_map(branch).collect();
                Found::new(look.clone(), those, all.is_cut)
            }))
        }
        // Whoever asks fills that in by itself, and a pane knows the names
        // its own shell said.
        Look::Nowhere | Look::Names => Ok(None),
    }
}

fn branch(branch: &flux_git::Branch) -> Option<Candidate> {
    let kind = Kind::Branch {
        is_current: branch.is_current,
    };
    Candidate::of(&branch.name, kind)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::ErrorKind;
    use std::path::Path;
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    use flux_complete::{Candidate, Kind, Look};
    use flux_git::{Unread, What, Why};
    use flux_lookup::Unlisted;
    use flux_mux::{Mux, PaneId, Tab};
    use flux_testdir::Scratch;
    use flux_testlog::{logged, logged_by, logged_here};
    use log::Level;

    use super::{CompletionAsked, EngineCompletions as _, Fault, SaidOnce, look_up, worker};
    use crate::inbox::Inbox;
    use crate::news::News;
    use crate::wake::Wake;

    // Only a thread that never comes waits this long.
    const DEADLINE: Duration = Duration::from_secs(20);

    fn a_pane() -> PaneId {
        let mux = Mux::new(None);
        mux.current_tab().map(Tab::focus).expect("a tab in front")
    }

    fn repository(head: &str) -> Scratch {
        let test = Scratch::for_this_test(&[]);
        let heads = test.path().join(".git/refs/heads/feat");
        fs::create_dir_all(&heads).expect("a folder");
        fs::write(heads.join("x"), "").expect("a file");
        fs::write(test.path().join(".git/HEAD"), head).expect("a file");
        test
    }

    // The real thread, over files made by hand.
    #[test]
    fn what_was_asked_comes_back_as_news_with_what_was_found_and_wakes_the_loop() {
        let test = repository("ref: refs/heads/feat/x");
        let (woke, wakes) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _still_waiting = woke.send(logged_here());
        }));
        let at = |under: &str| test.path().join(under);
        let head = vec![Candidate::of(b"feat", Kind::Folder)];
        let branch = vec![Candidate::of(b"feat/x", Kind::Branch { is_current: true })];
        let (_ran, _lines) = logged_by(|| {
            let mut worker = worker(messenger);
            for (number, look, found) in [
                (1, Look::Folder(at(".git/refs/heads")), Some(&head)),
                (2, Look::Folder(at(".git/HEAD")), None),
                (3, Look::Branches(at(".git/refs")), Some(&branch)),
                (4, Look::Branches("/".into()), None),
                (5, Look::Folder(at(".git/refs/heads/feat/gone")), None),
            ] {
                let pane = a_pane();
                let asked = CompletionAsked { pane, number, look };
                worker.look_up(asked.clone(), Instant::now());
                let lines = wakes.recv_timeout(DEADLINE).expect("it is told");
                assert!(!format!("{lines:?}").contains("refs"), "{lines:?}");
                let [News::Completion(answer)] = &*inbox.take() else {
                    panic!("one answer");
                };
                assert_eq!(answer.asked, asked);
                let candidates = answer.found.as_ref().map(|this| {
                    assert_eq!(*this.look(), asked.look);
                    this.candidates().iter().cloned().map(Some).collect()
                });
                assert_eq!(candidates.as_ref(), found, "{number}");
            }
        });
    }

    #[test]
    fn a_repository_that_cannot_be_read_is_a_fault_and_no_folder_is_none() {
        let test = repository("ref: refs/heads/feat/x");
        fs::create_dir_all(test.path().join(".git/packed-refs")).expect("a folder");
        let fault = Fault::Repository(Unread {
            what: What::Packed,
            why: Why::NotAFile,
        });
        let looked_up = |look| look_up(&look);
        let folder = || test.path().to_path_buf();
        assert_eq!(looked_up(Look::Branches(folder())), Err(fault));
        let gone = Look::Folder(Path::new("/no/such/folder").to_path_buf());
        assert_eq!(looked_up(gone), Ok(None));
    }

    #[test]
    fn each_fault_is_said_once_in_words_of_its_own() {
        let said = SaidOnce::default();
        let refused = Fault::Folder(Unlisted::System(ErrorKind::PermissionDenied));
        let not_gits = Fault::Repository(Unread {
            what: What::Head,
            why: Why::NotGits,
        });
        let ((), lines) = logged(|| {
            for fault in [refused, not_gits, refused, not_gits] {
                said.say(fault);
            }
        });
        let line = |fault| {
            let words = format!("a word in a box is not completed: {fault} (said once)");
            (Level::Warn, words)
        };
        assert_eq!(lines, [line(refused), line(not_gits)]);
    }
}
