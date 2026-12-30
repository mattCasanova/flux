use std::error::Error as _;
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;

use flux_file::{AppendError, append_private};
use flux_history::{ENDS_A_CUT_LINE, Entry, Merge, Wrote, of_flux, of_shell, own_line};

use crate::constants::{HISTORY_THREAD, LAST_WRITES, OWN_FILE, OWN_NAME, SHELLS_NAME};
use crate::fault::{Fault, Said};
use crate::files::{EndOfFile, Stamp, look, read_end};
use crate::questions::Questions;

// The commands run before, on the disk: Flux's own file and the shell's, on
// a thread of their own, as a disk may take any time. Both are read as it
// starts. The shell's is only ever read.
//
// A disk that has gone can hold the thread up for ever: then nothing more is
// read or kept, and nothing else in Flux waits on it. So its end is waited
// for a moment and no more.
pub struct HistoryWorker {
    questions: Arc<Questions<Asked>>,
    // Its other end goes with the thread.
    ended: Receiver<()>,
}

impl Debug for HistoryWorker {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct HistoryFiles {
    // The folder of what Flux keeps for the person, where there is one.
    pub folder: Option<PathBuf>,
    // The shell's own file, where it is known.
    pub shells: Option<ShellsHistory>,
}

// A shell's own file of the commands it ran, and which shell wrote it.
#[derive(Clone, PartialEq, Eq)]
pub struct ShellsHistory {
    pub file: PathBuf,
    pub wrote: Wrote,
}

impl Debug for ShellsHistory {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Debug for HistoryFiles {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

// What was found, oldest first: never none.
#[derive(Clone, PartialEq, Eq)]
pub enum Found {
    // All there was as Flux started, from before anything run since.
    Before(Vec<Entry>),
    // What other terminals ran since the last read.
    New(Vec<Entry>),
}

// Nor how many.
impl Debug for Found {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Asked {
    ReadAgain,
    Keep(Entry),
}

impl HistoryWorker {
    // `tell` is called on the thread. With no thread to be had there is no
    // history but of what is run from here on, which the log says.
    #[must_use]
    pub fn start<T>(files: HistoryFiles, tell: T) -> Self
    where
        T: Fn(Found) + Send + 'static,
    {
        let questions = Arc::new(Questions::default());
        let of_the_thread = Arc::clone(&questions);
        let (ends, ended) = channel();
        let started = thread::Builder::new()
            .name(HISTORY_THREAD.to_owned())
            .spawn(move || {
                let _said_by_its_drop = &ends;
                work(files, &of_the_thread, tell);
            });
        if let Err(error) = started {
            log::error!("no thread could be started for the history, and none is read: {error}");
        }
        Self { questions, ended }
    }

    // It never waits, and what was run in Flux before this is known by then.
    // Asked again with the last not yet answered it is one question, but for
    // what was run between the two.
    pub fn read_again(&self) {
        self.questions.change(|waiting| {
            if waiting.back() != Some(&Asked::ReadAgain) {
                waiting.push_back(Asked::ReadAgain);
            }
        });
    }

    // A command that was run in Flux.
    pub fn keep(&self, entry: Entry) {
        self.questions
            .change(|waiting| waiting.push_back(Asked::Keep(entry)));
    }
}

impl Drop for HistoryWorker {
    fn drop(&mut self) {
        self.questions
            .close(|asked| matches!(asked, Asked::Keep(_)));
        if self.ended.recv_timeout(LAST_WRITES) == Err(RecvTimeoutError::Timeout) {
            log::warn!("a disk does not answer: what was run last may not be in Flux's history");
        }
    }
}

fn work<T: Fn(Found)>(files: HistoryFiles, questions: &Questions<Asked>, tell: T) {
    let mut said = Said::default();
    let own = OwnFile::in_folder(files.folder);
    let mut shells = ShellsFile {
        file: files.shells,
        seen: None,
    };
    let of_the_shell = shells.read_if_changed(&mut said).unwrap_or_default();
    let (mut merge, before) = Merge::at_start(own.read(&mut said), of_the_shell);
    if !before.is_empty() {
        tell(Found::Before(before));
    }
    while let Some(asked) = questions.next() {
        let now = match asked {
            Asked::Keep(entry) => {
                keep(&entry, &mut merge, &own, &mut said);
                continue;
            }
            Asked::ReadAgain => shells.read_if_changed(&mut said),
        };
        // The file may hold what ran here since that was asked.
        for entry in to_keep(questions) {
            keep(&entry, &mut merge, &own, &mut said);
        }
        let new = now.map_or_default(|entries| merge.new_in(entries));
        if !new.is_empty() {
            tell(Found::New(new));
        }
    }
}

fn keep(entry: &Entry, merge: &mut Merge, own: &OwnFile, said: &mut Said) {
    merge.ran_here(entry);
    own.append(entry, said);
}

// All that wait to be kept, before their turn.
fn to_keep(questions: &Questions<Asked>) -> Vec<Entry> {
    let mut entries = Vec::new();
    questions.change(|waiting| {
        for asked in std::mem::take(waiting) {
            match asked {
                Asked::Keep(entry) => entries.push(entry),
                Asked::ReadAgain => waiting.push_back(Asked::ReadAgain),
            }
        }
    });
    entries
}

// Read once, as Flux starts. What another Flux adds to it after is in the
// shell's file too.
struct OwnFile(Option<(PathBuf, PathBuf)>);

impl OwnFile {
    fn in_folder(folder: Option<PathBuf>) -> Self {
        Self(folder.map(|folder| {
            let file = folder.join(OWN_FILE);
            (folder, file)
        }))
    }

    fn read(&self, said: &mut Said) -> Vec<Entry> {
        let Some((_, file)) = &self.0 else {
            return Vec::new();
        };
        read(file, None, said, OWN_NAME)
            .map_or_default(|(EndOfFile { bytes, begins }, _)| of_flux(&bytes, begins))
    }

    // One the same as the last too: the file then says when it was last run.
    fn append(&self, entry: &Entry, said: &mut Said) {
        let Some((folder, file)) = &self.0 else {
            return;
        };
        if let Err(error) = append_private(folder, file, &own_line(entry), ENDS_A_CUT_LINE) {
            said.once(&format!(
                "a command is not in {OWN_NAME}: {}",
                with_its_cause(&error)
            ));
        }
    }
}

fn with_its_cause(error: &AppendError) -> String {
    match error.source() {
        Some(cause) => format!("{error}: {cause}"),
        None => error.to_string(),
    }
}

struct ShellsFile {
    file: Option<ShellsHistory>,
    seen: Option<Stamp>,
}

impl ShellsFile {
    // None where there is nothing new, or no such file: a shell that never
    // saved a command has none.
    fn read_if_changed(&mut self, said: &mut Said) -> Option<Vec<Entry>> {
        let ShellsHistory { file, wrote } = self.file.as_ref()?;
        let (EndOfFile { bytes, begins }, stamp) = read(file, self.seen, said, SHELLS_NAME)?;
        self.seen = Some(stamp);
        let of_the_shell = of_shell(*wrote, &bytes, begins);
        if of_the_shell.is_damaged {
            said.once(&format!(
                "{SHELLS_NAME} is damaged in places, and is read as far as it can be"
            ));
        }
        Some(of_the_shell.entries)
    }
}

// None where it is as it was seen last, and where it cannot be read.
fn read(
    file: &Path,
    seen: Option<Stamp>,
    said: &mut Said,
    name: &str,
) -> Option<(EndOfFile, Stamp)> {
    let read = || match look(file)? {
        Some(stamp) if Some(stamp) != seen => Ok(Some((read_end(file, stamp)?, stamp))),
        Some(_) | None => Ok(None),
    };
    read().unwrap_or_else(|fault: Fault| {
        said.once(&format!("{name} {fault}"));
        None
    })
}
