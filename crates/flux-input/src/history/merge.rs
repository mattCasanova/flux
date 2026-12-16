//! Laying the shell's history file together with Flux's own, and
//! finding what is new in it.

use std::collections::{HashMap, HashSet};

use super::Ran;
use super::entry::{Entry, SAME_RUN, same};

/// How many commands from the end of the shell's file, as it was,
/// are looked for in the file as it is now, to find what is new in a
/// file that keeps no times.
const TAIL: usize = 8;

/// Where in `now` the commands begin that were not in `was`. A
/// shell that keeps no times can only be read this way.
///
/// A file that has only grown still begins as it did, and what is
/// new is what follows. A shell also cuts its file from the front,
/// so otherwise the end of `was` is looked for: the longest end (up
/// to [`TAIL`] commands) still in `now`, at the last place it is
/// found. When not even its last command is there the file was
/// rewritten beyond telling, and nothing in it is called new.
pub(super) fn fresh_from(was: &[String], now: &[String]) -> usize {
    if now.starts_with(was) {
        return was.len();
    }
    (1..=TAIL.min(was.len()))
        .rev()
        .find_map(|length| {
            let tail = was.get(was.len() - length..)?;
            now.windows(length)
                .rposition(|window| window == tail)
                .map(|start| start + length)
        })
        .unwrap_or(now.len())
}

/// Flux's own commands and the shell's as one list, oldest first,
/// and those of Flux's own (with times) that the shell's file does
/// not hold.
pub(super) fn merged(own: Vec<Entry>, shell: Vec<Entry>) -> (Vec<Entry>, Vec<Entry>) {
    // The shell's timed lines by command, to match Flux's own
    // against: each is matched once.
    let mut timed: HashMap<String, Vec<u64>> = HashMap::new();
    let mut known: HashSet<String> = HashSet::new();
    for entry in &shell {
        let command = same(&entry.command);
        if let Some(at) = entry.at {
            timed.entry(command.clone()).or_default().push(at);
        }
        known.insert(command);
    }
    let mut old: Vec<Entry> = Vec::new();
    // Flux's own that the shell's file does not hold, each with
    // its time: only an entry that has one gets this far.
    let mut left: Vec<(u64, Entry)> = Vec::new();
    let mut timed_here: HashSet<String> = HashSet::new();
    for entry in own {
        let command = same(&entry.command);
        let Some(at) = entry.at else {
            // An old line of Flux's: kept only if the shell has no
            // such command.
            if !known.contains(&command) {
                old.push(entry);
            }
            continue;
        };
        let in_shell = timed.get_mut(&command).and_then(|times| {
            let found = times
                .iter()
                .position(|shell_at| shell_at.abs_diff(at) <= SAME_RUN)?;
            Some(times.remove(found))
        });
        timed_here.insert(command);
        if in_shell.is_none() {
            left.push((at, entry));
        }
    }

    // By time; a shell line without one goes with the line before
    // it, unless Flux knows when that command ran.
    let mut keyed: Vec<(u64, u8, Entry)> = Vec::with_capacity(old.len() + shell.len() + left.len());
    keyed.extend(old.into_iter().map(|entry| (0, 0, entry)));
    let mut last = 0;
    for entry in shell {
        match entry.at {
            Some(at) => last = at,
            None if timed_here.contains(&same(&entry.command)) => continue,
            None => {}
        }
        keyed.push((last, 1, entry));
    }
    keyed.extend(left.iter().cloned().map(|(at, entry)| (at, 2, entry)));
    keyed.sort_by_key(|(key, source, _)| (*key, *source));
    let left = left.into_iter().map(|(_, entry)| entry).collect();
    (keyed.into_iter().map(|(.., entry)| entry).collect(), left)
}

pub(super) fn entries_of(shell: Vec<Ran>) -> Vec<Ran> {
    shell
        .into_iter()
        .filter(|(command, _)| !command.trim().is_empty())
        .collect()
}
