use std::fmt;
use std::path::PathBuf;
use std::time::Instant;

use flux_lookup::{Entry, LookupWorker, look_at};
use flux_mux::PaneId;

use crate::inbox::Messenger;
use crate::news::News;

// Who says what of a line being typed is on the disk, met at a trait as the
// branches are, so a test asks none. It is asked and never waits: the answer
// comes later, as news, and the line has its colors without it until then.
pub trait EnginePaths: fmt::Debug {
    fn look_at(&mut self, asked: PathsAsked, now: Instant);
    // More of one path: what is there, for the card beside a menu's row.
    fn look_closely(&mut self, asked: DetailAsked, now: Instant);
}

// A worker for each: one looks up the last thing asked and no other, and a
// row's card is not to take a line's colors from it.
#[derive(Debug)]
pub(crate) struct DiskLooks {
    paths: LookupWorker<PathsAsked>,
    details: LookupWorker<DetailAsked>,
}

impl EnginePaths for DiskLooks {
    fn look_at(&mut self, asked: PathsAsked, now: Instant) {
        self.paths.ask(asked, now);
    }

    fn look_closely(&mut self, asked: DetailAsked, now: Instant) {
        self.details.ask(asked, now);
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct PathsAsked {
    pub pane: PaneId,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PathsFound {
    pub asked: PathsAsked,
    // Of each, whether anything is there.
    pub there: Vec<bool>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DetailAsked {
    pub pane: PaneId,
    pub path: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DetailFound {
    pub asked: DetailAsked,
    pub entry: Entry,
}

// It names a file of a person's.
impl fmt::Debug for DetailAsked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a path of {:?}, hidden", self.pane)
    }
}

// They are a person's words.
impl fmt::Debug for PathsAsked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} paths of {:?}, hidden", self.paths.len(), self.pane)
    }
}

// A link is there though what it leads to is not, and no link is followed to
// another disk to find out.
pub(crate) fn worker(messenger: Messenger) -> DiskLooks {
    let of_details = messenger.clone();
    DiskLooks {
        paths: LookupWorker::start(move |asked: PathsAsked| {
            let there = asked.paths.iter();
            let there = there.map(|path| path.symlink_metadata().is_ok()).collect();
            messenger.tell(News::Paths(PathsFound { asked, there }));
        }),
        details: LookupWorker::start(move |asked: DetailAsked| {
            let entry = look_at(&asked.path);
            of_details.tell(News::Detail(DetailFound { asked, entry }));
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    use flux_lookup::{Entry, What};
    use flux_mux::{Mux, Tab};
    use flux_testdir::Scratch;

    use super::{DetailAsked, EnginePaths as _, worker};
    use crate::inbox::Inbox;
    use crate::news::News;
    use crate::wake::Wake;

    // Only a thread that never comes waits this long.
    const DEADLINE: Duration = Duration::from_secs(20);

    // The real thread, over a file made by hand.
    #[test]
    fn what_is_at_a_path_comes_back_as_news_and_wakes_the_loop() {
        let test = Scratch::for_this_test(&[("notes.md", "four")]);
        fs::create_dir_all(test.path().join("src")).expect("a folder");
        let (woke, wakes) = channel();
        let (inbox, messenger) = Inbox::new(Wake::new(move || {
            let _still_waiting = woke.send(());
        }));
        let mux = Mux::new(None);
        let pane = mux.current_tab().map(Tab::focus).expect("a tab in front");
        let mut worker = worker(messenger);
        for (name, wanted) in [
            ("notes.md", Some(What::File { bytes: 4 })),
            ("src", Some(What::Folder { items: Some(0) })),
            ("gone", None),
        ] {
            let path = test.path().join(name);
            let asked = DetailAsked { pane, path };
            worker.look_closely(asked.clone(), Instant::now());
            wakes.recv_timeout(DEADLINE).expect("it is told");
            let [News::Detail(found)] = &*inbox.take() else {
                panic!("one answer");
            };
            assert_eq!(found.asked, asked);
            let what = match &found.entry {
                Entry::There { what, .. } => Some(what.clone()),
                Entry::Gone | Entry::Unread => None,
            };
            assert_eq!(what, wanted, "{name}");
        }
    }

    #[test]
    fn a_path_asked_of_is_not_printed() {
        let mux = Mux::new(None);
        let pane = mux.current_tab().map(Tab::focus).expect("a tab in front");
        let asked = DetailAsked {
            pane,
            path: "/secret/plans.md".into(),
        };
        assert!(!format!("{asked:?}").contains("secret"));
    }
}
