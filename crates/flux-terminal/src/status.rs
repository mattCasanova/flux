use std::collections::BTreeMap;
use std::fmt;

use flux_paneframe::{BlockId, HiddenBytes, ProgramSays};
use flux_screenbuffer::OSC_BETWEEN_PARTS;

use crate::constants::{STATUS, STATUS_MOST_BYTES, STATUS_MOST_RECORDS, STATUS_QUESTION};
use crate::status::report::Report;

mod report;

// What the program in a pane says it is doing: the Program Status
// Protocol (OSC 7501, revision 0.4), as the old Flux read it. A program
// first asks whether the terminal listens, and one that is answered goes
// on to report: "working", "blocked", "done". Claude Code speaks it.
//
// Every report puts a record in the place of the one with its id (`a/b`
// is under `a`, and the one with no id is the program itself). What comes
// in is a program's text and is trusted with nothing: its sizes are
// capped, and nothing here is written back but the one fixed answer.
//
// The records are those of one command. No program says that it has gone,
// so what was said under another command, or under none, stands for
// nothing.
#[derive(Default)]
pub(crate) struct Records {
    under: Option<BlockId>,
    by_id: BTreeMap<String, (Record, u64)>,
    // Counts the reports, to know which record is the stalest.
    reports: u64,
}

// What one report said, in the place of all that was said under its id
// before: its state, and where it gave them how far its work has got, of
// a hundred, and its line of what goes on.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Record {
    pub(crate) says: ProgramSays,
    pub(crate) done: Option<u8>,
    pub(crate) doing: Option<HiddenBytes>,
}

// The program asked whether anyone listens. Only this file makes one, and
// of no byte of the program's: so it can be answered (`answers.rs`).
pub(crate) struct Asked(());

impl Records {
    // Takes in an OSC, with the command that runs at its byte, which is
    // asked for only where the OSC is a report.
    pub(crate) fn hear<R>(&mut self, payload: &[u8], running: R) -> Option<Asked>
    where
        R: FnOnce() -> Option<BlockId>,
    {
        let body = body(payload)?;
        if body.trim() == STATUS_QUESTION {
            return Some(Asked(()));
        }
        let report = Report::read(body).ok()?;
        let running = running();
        if self.under != running {
            self.by_id.clear();
            self.under = running;
        }
        match report {
            Report::Clear { id } => self.clear(&id),
            Report::Says { id, record } => self.keep(id, record),
            Report::Nothing => {}
        }
        None
    }

    // The most pressing of what the command that runs has said, and
    // nothing where it has said nothing. Among those as pressing, the
    // program's own, whose id is empty and so comes first: the old
    // Flux's.
    pub(crate) fn lead(&self, running: Option<BlockId>) -> Option<&Record> {
        let said_under_it = running.is_some() && running == self.under;
        let records = self.by_id.values().map(|(record, _)| record);
        let most = records.rev().max_by_key(|record| record.says);
        most.filter(|_| said_under_it)
    }

    // The record named and all under it, and with no id all of them.
    fn clear(&mut self, id: &str) {
        let under = format!("{id}/");
        self.by_id
            .retain(|key, _| !(id.is_empty() || key == id || key.starts_with(&under)));
    }

    // Over the most kept, the stalest go.
    fn keep(&mut self, id: String, record: Record) {
        self.reports = self.reports.saturating_add(1);
        self.by_id.insert(id, (record, self.reports));
        while self.by_id.len() > STATUS_MOST_RECORDS {
            let stalest = self.by_id.iter().min_by_key(|(_, (_, at))| *at);
            let Some(stalest) = stalest.map(|(key, _)| key.clone()) else {
                break;
            };
            self.by_id.remove(&stalest);
        }
    }
}

// What follows `7501;` in a status OSC that is no longer than one may be.
fn body(payload: &[u8]) -> Option<&str> {
    let rest = payload.strip_prefix(STATUS.as_bytes())?;
    let body = rest.strip_prefix(&[OSC_BETWEEN_PARTS])?;
    if body.len() > STATUS_MOST_BYTES {
        return None;
    }
    str::from_utf8(body).ok()
}

// By their count alone: an id is a program's text.
impl fmt::Debug for Records {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Records({})", self.by_id.len())
    }
}

#[cfg(test)]
mod tests {
    use flux_paneframe::ProgramSays;

    use super::{Record, Records};
    use crate::constants::STATUS_MOST_RECORDS;

    const fn said(says: ProgramSays) -> Record {
        Record {
            says,
            done: None,
            doing: None,
        }
    }

    #[test]
    fn over_the_most_records_kept_the_stalest_go() {
        let mut records = Records::default();
        records.keep("first".to_owned(), said(ProgramSays::Blocked));
        for id in 0..STATUS_MOST_RECORDS {
            records.keep(format!("{id}"), said(ProgramSays::Working));
        }
        assert_eq!(records.by_id.len(), STATUS_MOST_RECORDS);
        assert!(!records.by_id.contains_key("first"));
    }

    #[test]
    fn a_clear_takes_the_record_named_and_those_under_it_and_no_other() {
        let mut records = Records::default();
        for id in ["a", "a/b", "ab", ""] {
            records.keep(id.to_owned(), said(ProgramSays::Working));
        }
        records.clear("a");
        let left: Vec<&str> = records.by_id.keys().map(String::as_str).collect();
        assert_eq!(left, ["", "ab"]);
        records.clear("");
        assert!(records.by_id.is_empty());
    }
}
