//! Program status: what the program in a pane says it is doing.
//!
//! The Program Status Protocol (OSC 7501, revision 0.4) lets a program
//! tell its terminal "working", "blocked on a question", "done". A
//! program first asks whether the terminal listens (`OSC 7501 ; ?`);
//! one that does answers, and from then on gets reports like
//! `OSC 7501 ; state=blocked : kind=permission`. Claude Code speaks
//! it; nothing in it is Claude's own.
//!
//! This file is the protocol and nothing else: bytes in, records out.
//! Every report replaces its record whole. Records are named by `id`
//! (`a/b` sits under `a`); the one with no id is the program itself.
//! What comes in is another program's text and is trusted with
//! nothing: sizes are capped, text with control characters is
//! refused, and nothing here ever writes back but the one answer to
//! the question.

use std::collections::BTreeMap;

mod report;

pub(crate) use report::base64;

use report::Report;

/// The longest a whole sequence may be, and the most records kept.
const MOST_BYTES: usize = 4096;
const MOST_RECORDS: usize = 256;

/// What Flux writes back when asked whether it listens: the states
/// and kinds it understands.
pub const ANSWER: &str =
    "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";

/// What a program says it is doing. In order of how much it wants
/// the person: nothing, finished, failed, at work, stopped for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Nothing going on.
    Idle,
    /// It finished what it was doing.
    Done,
    /// It stopped on a failure.
    Error,
    /// It is at work.
    Working,
    /// It has stopped for the person; [`Kind`] says why.
    Blocked,
}

/// Why a blocked program is blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It wants leave to do something.
    Permission,
    /// It has asked the person a question.
    Question,
    /// It needs the person to sign in.
    Auth,
}

/// One report, as last made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// What the program said it is doing.
    pub state: State,
    /// Only with [`State::Blocked`].
    pub kind: Option<Kind>,
    /// 0 to 100; only with working or blocked.
    pub progress: Option<u8>,
    /// The program's short name (`claude-code`): not a label.
    pub app: Option<String>,
    /// A label, and a line of what is going on. Plain text.
    pub title: Option<String>,
    /// A line of what is going on. Plain text.
    pub msg: Option<String>,
}

/// What a sequence turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// The question: answer it with [`ANSWER`].
    Question,
    /// A report that changed the records.
    Report,
    /// Nothing Flux can use; nothing changed.
    Nothing,
}

/// A pane's records, by id (`""` is the program itself).
#[derive(Debug, Default)]
pub struct Records {
    by_id: BTreeMap<String, (Record, u64)>,
    /// Counts reports, to know which record is the stalest.
    reports: u64,
}

/// The records of a pane in one glance: its most pressing state, and
/// the words that go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The most pressing state among the records.
    pub state: State,
    /// From the record that state came from (the program's own first).
    pub kind: Option<Kind>,
    /// The line of what is going on, from that same record.
    pub msg: Option<String>,
    /// How far along, 0 to 100, from that same record.
    pub progress: Option<u8>,
    /// The program's own label and name, if it gave them.
    pub title: Option<String>,
    /// The program's short name (`claude-code`): from its own record,
    /// or else from the record the state came from.
    pub app: Option<String>,
    /// Records under the program's own (an agent's helpers): how many
    /// are working or blocked, and how many there are.
    pub busy_under: usize,
    /// How many records there are under the program's own.
    pub under: usize,
}

impl Records {
    /// Take in the body of one sequence: what follows `OSC 7501 ;`.
    pub fn hear(&mut self, body: &[u8]) -> Heard {
        if body.len() > MOST_BYTES {
            return Heard::Nothing;
        }
        let Ok(body) = std::str::from_utf8(body) else {
            return Heard::Nothing;
        };
        if body.trim() == "?" {
            return Heard::Question;
        }
        let Ok(report) = Report::read(body) else {
            return Heard::Nothing;
        };
        if report.clear {
            self.clear(&report.id)
        } else {
            self.keep(report)
        }
    }

    /// Drop the record named and all under it; with no id, all.
    fn clear(&mut self, id: &str) -> Heard {
        let under = format!("{id}/");
        let before = self.by_id.len();
        self.by_id
            .retain(|key, _| !(id.is_empty() || key.as_str() == id || key.starts_with(&under)));
        if self.by_id.len() == before {
            Heard::Nothing
        } else {
            Heard::Report
        }
    }

    /// Put a report's record in place of the one with its id; a
    /// report that names no state is nothing. Over the most records
    /// kept, the stalest go.
    fn keep(&mut self, report: Report) -> Heard {
        let Report {
            state: Some(state),
            id,
            mut record,
            ..
        } = report
        else {
            return Heard::Nothing;
        };
        record.state = state;
        if state != State::Blocked {
            record.kind = None;
        }
        if !matches!(state, State::Working | State::Blocked) {
            record.progress = None;
        }
        self.reports += 1;
        self.by_id.insert(id, (record, self.reports));
        while self.by_id.len() > MOST_RECORDS {
            let stalest = self
                .by_id
                .iter()
                .min_by_key(|(_, (_, at))| *at)
                .map(|(id, _)| id.clone());
            match stalest {
                Some(id) => self.by_id.remove(&id),
                None => break,
            };
        }
        Heard::Report
    }

    /// The program is gone, or the shell is back at its prompt:
    /// nothing it said stands. True if there was anything.
    pub fn forget(&mut self) -> bool {
        let had = !self.by_id.is_empty();
        self.by_id.clear();
        had
    }

    /// The records in one glance; `None` when there are none.
    #[must_use]
    pub fn summary(&self) -> Option<Summary> {
        // The most pressing state; among equals, the program's own
        // record (the empty id sorts first).
        let (_, (lead, _)) = self
            .by_id
            .iter()
            .rev()
            .max_by_key(|(_, (record, _))| record.state)?;
        let own = self.by_id.get("").map(|(record, _)| record);
        let under = self.by_id.keys().filter(|id| !id.is_empty());
        Some(Summary {
            state: lead.state,
            kind: lead.kind,
            msg: lead.msg.clone(),
            progress: lead.progress,
            title: own.and_then(|record| record.title.clone()),
            app: own
                .and_then(|record| record.app.clone())
                .or_else(|| lead.app.clone()),
            busy_under: self
                .by_id
                .iter()
                .filter(|(id, (record, _))| {
                    !id.is_empty() && matches!(record.state, State::Working | State::Blocked)
                })
                .count(),
            under: under.count(),
        })
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.by_id.len()
    }
}

#[cfg(test)]
mod tests;
