use std::collections::{HashMap, HashSet};
use std::fmt::{self, Debug, Formatter};

use crate::constants::{MOST_COMMANDS, TAIL};
use crate::entry::{Entry, each_once};
use crate::runs::Runs;

// The shell's history file laid together with Flux's own, and what the
// shell's gains after. The rules are the old Flux's.
//
// The shell's file is the main one: it holds what was run in every terminal.
// Flux's own holds what was run in Flux, for a shell that saves late or not
// at all. So a command run in Flux is in both. Where the shell keeps times
// each of Flux's own is matched with the shell's line of the same run, the
// same command noted within a moment, and is there once. Nothing else is
// taken for a double, but for a command run again straight after itself.
#[derive(Default)]
pub struct Merge {
    // Run in Flux, and not yet seen in the shell's file: for one that keeps
    // times, when.
    unmatched: Runs,
    // For one that keeps none, where a line is told by its words alone, how
    // often. None that ran before Flux started is counted: one the shell
    // never writes would wait for ever, and be taken for another terminal's.
    waiting: HashMap<String, usize>,
    // The shell's lines that have a time, all that were ever seen.
    taken: HashSet<Entry>,
    // Those that have none, in the shell's order, as last seen.
    untimed: Vec<String>,
}

impl Debug for Merge {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

impl Merge {
    // Both files as they are when Flux starts, as one list, oldest first, and
    // no more of it than a history keeps. The list is by time. A line of the
    // shell's with none stays behind the one before it in its file, and is
    // left out where Flux ran that command and so knows when. So a shell that
    // keeps no times has its commands before Flux's own.
    #[must_use]
    pub fn at_start(own: Vec<Entry>, shell: Vec<Entry>) -> (Self, Vec<Entry>) {
        let is_timed = |entry: &&Entry| entry.at().is_some();
        let mut merge = Self {
            taken: shell.iter().filter(is_timed).cloned().collect(),
            untimed: untimed(&shell),
            ..Self::default()
        };
        let mut in_the_shells = Runs::of(&shell);
        let known: HashSet<String> = shell.iter().map(Entry::words).collect();
        let mut timed_here: HashSet<String> = HashSet::new();
        let mut keyed: Vec<(u64, Whose, Entry)> = Vec::with_capacity(own.len() + shell.len());
        for entry in own {
            let words = entry.words();
            let Some(at) = entry.at() else {
                if !known.contains(&words) {
                    keyed.push((0, Whose::FluxBeforeTimes, entry));
                }
                continue;
            };
            if !in_the_shells.strike(&words, at) {
                merge.unmatched.note(words.clone(), at);
                keyed.push((at, Whose::Flux, entry));
            }
            timed_here.insert(words);
        }
        let mut moment = 0;
        for entry in shell {
            match entry.at() {
                Some(at) => moment = at,
                None if timed_here.contains(&entry.words()) => continue,
                None => {}
            }
            keyed.push((moment, Whose::Shell, entry));
        }
        keyed.sort_by_key(|(at, whose, _)| (*at, *whose));
        let list = each_once(keyed.into_iter().map(|(.., entry)| entry));
        (merge, newest(list))
    }

    // Flux has noted this run itself. The shell will write it too, and it is
    // then known for the same one.
    pub fn ran_here(&mut self, entry: &Entry) {
        let words = entry.words();
        if let Some(at) = entry.at() {
            self.unmatched.note(words.clone(), at);
        }
        *self.waiting.entry(words).or_default() += 1;
    }

    // What is new in the shell's file, handed all of it as it is now: what
    // other terminals ran since it was last handed in, in the file's order,
    // so one that saved late is among the newest until Flux starts anew.
    #[must_use]
    pub fn new_in(&mut self, shell: Vec<Entry>) -> Vec<Entry> {
        let now = untimed(&shell);
        // One being written anew is caught empty, or as far as it is by then:
        // it will be whole again, and what it held is no news.
        let is_half_written = now.len() < self.untimed.len() && self.untimed.starts_with(&now);
        let seen = if is_half_written {
            now.len()
        } else {
            let seen = seen_of(&self.untimed, &now);
            self.untimed = now;
            seen
        };
        let mut nth = 0;
        let mut new = Vec::new();
        for entry in shell {
            let is_new = if entry.at().is_some() {
                self.taken.insert(entry.clone())
            } else {
                nth += 1;
                nth > seen
            };
            if is_new && !self.was_run_here(&entry) {
                new.push(entry);
            }
        }
        newest(each_once(new))
    }

    fn was_run_here(&mut self, entry: &Entry) -> bool {
        let words = entry.words();
        if let Some(at) = entry.at() {
            return self.unmatched.strike(&words, at);
        }
        let Some(runs) = self.waiting.get_mut(&words) else {
            return false;
        };
        *runs -= 1;
        if *runs == 0 {
            self.waiting.remove(&words);
        }
        true
    }
}

// Which goes first of those of one moment.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Whose {
    FluxBeforeTimes,
    Shell,
    Flux,
}

fn untimed(shell: &[Entry]) -> Vec<String> {
    shell
        .iter()
        .filter(|entry| entry.at().is_none())
        .map(|entry| entry.command().to_owned())
        .collect()
}

fn newest(mut entries: Vec<Entry>) -> Vec<Entry> {
    let past = entries.len().saturating_sub(MOST_COMMANDS);
    entries.drain(..past);
    entries
}

// How many of `now` were in `was`: a file that keeps no times can only be
// read this way.
//
// One that has only grown begins as it did. A shell also cuts its file from
// the front, and then the end of `was` is looked for: the longest end still
// in `now`, at the last place it is. Where not even its last command is there
// the file was written anew beyond telling, and nothing in it is called new.
fn seen_of(was: &[String], now: &[String]) -> usize {
    if now.starts_with(was) {
        return was.len();
    }
    (1..=TAIL.min(was.len()))
        .rev()
        .find_map(|length| {
            let end = was.get(was.len() - length..)?;
            now.windows(length)
                .rposition(|window| window == end)
                .map(|start| start + length)
        })
        .unwrap_or(now.len())
}

#[cfg(test)]
mod tests {
    use super::seen_of;

    fn list(names: &str) -> Vec<String> {
        names.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn where_the_new_commands_begin() {
        for (was, now, seen) in [
            ("", "a b", 0),
            ("a b", "a b", 2),
            ("a b", "a b c", 2),
            // Cut from the front.
            ("a b", "b c", 1),
            // None of it is there any more.
            ("a b", "x y", 2),
            ("a b", "", 0),
            ("ls ls", "ls ls ls pwd", 2),
            ("ls", "ls pwd ls", 1),
            // Cut, and at the last place the old end is found.
            ("x ls ls", "ls ls ls pwd", 3),
            // The old end is two commands here, not its last alone: `ls` was
            // run again since.
            ("x pwd ls", "pwd ls cd ls", 2),
        ] {
            assert_eq!(seen_of(&list(was), &list(now)), seen, "{was:?}, {now:?}");
        }
        let long: Vec<String> = (0..20_u8).map(|nth| format!("c{nth}")).collect();
        let mut longer = long[5..].to_vec();
        longer.push("new".to_owned());
        assert_eq!(seen_of(&long, &longer), 15);
    }
}
