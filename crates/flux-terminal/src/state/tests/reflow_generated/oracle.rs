//! What the generated runs hold every block to at a change: read
//! just before it, compared just after.
//!
//! A block placed starts on the line it started on (its first line
//! reads as it did), holds its own token where the token still is,
//! holds no token it did not hold, and keeps only its own line. A
//! block whose header and token are both still whole on the grid is
//! placed: but for one that started inside a logical line, and one
//! whose rows reach under the cursor's line at a wider screen
//! (alacritty cuts rows there, and can split the cursor's line).
//! Every block not placed is counted in the change's summary line,
//! under a named outcome. What breaks a rule is counted, not
//! asserted at once, so a build can be measured whole.

use super::*;
use crate::spans::{Entry, Ran};

/// A block as read before a change.
pub(super) struct Seen {
    /// Its first line, and its header's lines.
    first: String,
    header: Vec<String>,
    /// Its own token's line, when that is in its rows.
    token: Option<String>,
    /// The tokens of every block found in its rows.
    tokens: HashSet<usize>,
    /// Its rows reach under the cursor's line: it starts there, or
    /// it has ended and holds that line.
    below: bool,
    /// It started inside a logical line.
    mid: bool,
}

/// The blocks read before a change, by tag, and how many more had a
/// span with their first line gone from the grid already.
pub(super) struct Before {
    blocks: BTreeMap<usize, Seen>,
    gone: usize,
    /// The text of the cursor's logical line.
    cursor_line: String,
}

/// What a change is, for which losses it allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Change {
    Wider,
    Narrower,
    /// A full-screen program left, the width changed under it.
    Program,
    /// A full-screen program left, only the rows changed under it:
    /// no block is read again, and none is lost but by the history.
    Rows,
}

/// What the checks found over a run.
#[derive(Debug, Default)]
pub(super) struct Tally {
    pub(super) placed: usize,
    /// Blocks whole after a change, so held to be placed.
    pub(super) whole: usize,
    /// Blocks placed whose rows reached under the cursor's line.
    pub(super) placed_below: usize,
    /// Blocks lost, by the outcome the summary line names.
    pub(super) outcomes: BTreeMap<String, usize>,
    /// Rules broken, by which, and the first few in full.
    pub(super) wrong: BTreeMap<&'static str, usize>,
    pub(super) examples: Vec<String>,
}

impl Tally {
    /// Another run's tally added in; its examples named by its seed.
    pub(super) fn absorb(&mut self, other: Self, seed: u64) {
        self.placed += other.placed;
        self.whole += other.whole;
        self.placed_below += other.placed_below;
        for (name, count) in other.outcomes {
            *self.outcomes.entry(name).or_default() += count;
        }
        for (rule, count) in other.wrong {
            *self.wrong.entry(rule).or_default() += count;
        }
        self.examples.extend(
            other
                .examples
                .into_iter()
                .map(|example| format!("seed {seed}, {example}")),
        );
        self.examples.truncate(3);
    }

    pub(super) fn broke(&mut self, rule: &'static str, example: impl FnOnce() -> String) {
        *self.wrong.entry(rule).or_default() += 1;
        if self.examples.len() < 3 {
            self.examples.push(format!("{rule}: {}", example()));
        }
    }

    /// Each error logged is a rule broken: the runs are all of
    /// things a terminal is sent.
    pub(super) fn errors(&mut self, log: &[(Level, String)]) {
        for line in at(log, Level::Error) {
            self.broke("an error logged", || line.to_string());
        }
    }

    /// The blocks a change's summary lines say were lost, added up by
    /// outcome; how many in all.
    fn summed(&mut self, log: &[(Level, String)]) -> usize {
        let mut lost = 0;
        for line in at(log, Level::Debug) {
            let Some(outcomes) = line.strip_prefix("a change of width lost ") else {
                continue;
            };
            for part in outcomes
                .split(": ")
                .nth(1)
                .into_iter()
                .flat_map(|list| list.split(", "))
            {
                let Some((name, count)) = part.rsplit_once(' ') else {
                    continue;
                };
                let count: usize = count
                    .parse()
                    .unwrap_or_else(|_| panic!("a count in {line:?}"));
                *self.outcomes.entry(name.to_string()).or_default() += count;
                lost += count;
            }
        }
        lost
    }
}

/// The tag of the token a line starts with (`t12!`), if it does.
fn token_of(line: &str) -> Option<usize> {
    let digits = line.strip_prefix('t')?;
    let end = digits.find('!')?;
    digits.get(..end)?.parse().ok()
}

/// Which block a span is: its exit code, or the one running (a span
/// with neither is the waiting prompt).
fn identity(entry: &Entry, running: Option<usize>) -> Option<usize> {
    match entry.span.exit_code {
        Some(code) => usize::try_from(code).ok(),
        None => running,
    }
}

/// Every logical line on the grid, top to bottom, with its first row.
fn grid_lines(state: &TerminalState) -> Vec<(i64, String)> {
    let top = -num::i64_from_usize(state.term.grid().history_size());
    let bottom = num::i64_from_usize(state.rows);
    let mut lines = Vec::new();
    let mut l = top;
    while l < bottom {
        lines.push((l, state.logical_line_text(l)));
        l = state.logical_line_end(l);
    }
    lines
}

/// The rows of a span: from its first to its end, or to the screen's
/// bottom while it runs.
fn rows_of(state: &TerminalState, entry: &Entry) -> std::ops::Range<i64> {
    let history = state.term.grid().history_size();
    let bottom = num::i64_from_usize(state.rows);
    let first = state.tracker.line(history, entry.span.prompt_start);
    let end = entry
        .span
        .end
        .map_or(bottom, |end| state.tracker.line(history, end).min(bottom));
    first..end
}

/// The texts of the logical lines that start in `rows`.
fn inside<'a>(lines: &'a [(i64, String)], rows: &std::ops::Range<i64>) -> Vec<&'a String> {
    lines
        .iter()
        .filter(|(row, _)| rows.contains(row))
        .map(|(_, text)| text)
        .collect()
}

/// The text of the logical line the cursor is on: its row, and the
/// rows above that run on into it.
fn cursor_line(state: &TerminalState) -> String {
    let top = -num::i64_from_usize(state.term.grid().history_size());
    let mut line = i64::from(state.term.grid().cursor.point.line.0);
    while line > top && state.row_wraps(line - 1) {
        line -= 1;
    }
    state.logical_line_text(line)
}

/// The blocks with a span now, as the checks read them.
pub(super) fn record(
    state: &TerminalState,
    header_lines: usize,
    running: Option<usize>,
    mid: &HashSet<usize>,
) -> Before {
    let lines = grid_lines(state);
    let cursor_row = i64::from(state.term.grid().cursor.point.line.0);
    let mut before = Before {
        blocks: BTreeMap::new(),
        gone: 0,
        cursor_line: cursor_line(state),
    };
    for entry in state.tracker.entries() {
        let Some(tag) = identity(entry, running) else {
            continue;
        };
        let rows = rows_of(state, entry);
        if rows.start < lines[0].0 {
            before.gone += 1;
            continue;
        }
        let texts = inside(&lines, &rows);
        let mut header = Vec::new();
        let mut line = rows.start;
        while header.len() < header_lines && line < num::i64_from_usize(state.rows) {
            header.push(state.logical_line_text(line));
            line = state.logical_line_end(line);
        }
        before.blocks.insert(
            tag,
            Seen {
                first: state.logical_line_text(rows.start),
                header,
                token: texts
                    .iter()
                    .find(|text| token_of(text) == Some(tag))
                    .map(|text| (*text).clone()),
                tokens: texts.iter().filter_map(|text| token_of(text)).collect(),
                below: rows.start > cursor_row
                    || (entry.span.end.is_some() && rows.contains(&cursor_row)),
                mid: mid.contains(&tag),
            },
        );
    }
    before
}

/// What a check needs besides the grid: the change, the block
/// running, the line each tag ran, and what the change logged.
pub(super) struct Context<'a> {
    pub(super) change: Change,
    pub(super) running: Option<usize>,
    pub(super) ran: &'a [String],
    pub(super) log: &'a [(Level, String)],
}

/// The blocks after a change, held to what was read before it.
pub(super) fn check(
    state: &TerminalState,
    before: &Before,
    context: &Context<'_>,
    tally: &mut Tally,
) {
    let lines = grid_lines(state);
    let mut placed = HashSet::new();
    for entry in state.tracker.entries() {
        let rows = rows_of(state, entry);
        let Some(tag) = identity(entry, context.running) else {
            continue;
        };
        let Some(seen) = before.blocks.get(&tag) else {
            // Its first line was gone before, and nothing read it again.
            let kept_as_it_was = context.change == Change::Rows && rows.start < lines[0].0;
            if !kept_as_it_was {
                tally.broke("a span that was not there before", || {
                    format!("block {tag}\n{}", picture(state))
                });
            }
            continue;
        };
        placed.insert(tag);
        // Output read with a program's leaving can push a header out
        // of the scrollback after the change; the rest of its block
        // stays, as it does at any time.
        if rows.start >= lines[0].0 {
            check_placed(state, &lines, (tag, seen, entry, &rows), context, tally);
        }
    }
    // A wider screen that leaves the cursor a row of its own splits
    // its line, and no count under it can be checked: only then may a
    // whole block under the cursor go unplaced.
    let split = context.change == Change::Wider && cursor_line(state) != before.cursor_line;
    for (tag, seen) in &before.blocks {
        if placed.contains(tag) || seen.mid || (split && seen.below) || !whole(&lines, seen) {
            continue;
        }
        tally.whole += 1;
        tally.broke("a whole block not placed", || {
            format!(
                "block {tag}, {:?}, {:?}\n{}",
                seen.header,
                seen.token,
                picture(state)
            )
        });
    }
    let lost = before.blocks.len() - placed.len() + before.gone;
    let named = tally.summed(context.log);
    if named != lost && context.change != Change::Rows {
        tally.broke("a block lost with no outcome named", || {
            format!("{lost} lost, {named} named\n{}", picture(state))
        });
    }
}

/// The rules for one block placed.
fn check_placed(
    state: &TerminalState,
    lines: &[(i64, String)],
    (tag, seen, entry, rows): (usize, &Seen, &Entry, &std::ops::Range<i64>),
    context: &Context<'_>,
    tally: &mut Tally,
) {
    tally.placed += 1;
    tally.placed_below += usize::from(seen.below);
    tally.whole += usize::from(whole(lines, seen));
    if state.logical_line_text(rows.start) != seen.first {
        tally.broke("a first line not its own", || {
            format!("block {tag}: {:?}\n{}", seen.first, picture(state))
        });
    }
    let texts = inside(lines, rows);
    if let Some(other) = texts
        .iter()
        .filter_map(|text| token_of(text))
        .find(|other| *other != tag && !seen.tokens.contains(other))
    {
        tally.broke("another block's token held", || {
            format!("block {tag} holds {other}'s\n{}", picture(state))
        });
    }
    if let Some(token) = &seen.token
        && lines.iter().any(|(_, text)| text == token)
        && !texts.contains(&token)
    {
        tally.broke("its own token out of its rows", || {
            format!("block {tag}: {token:?}\n{}", picture(state))
        });
    }
    if let Ran::Kept { line, .. } = &entry.ran
        && Some(line) != context.ran.get(tag)
    {
        tally.broke("a line kept that it did not run", || {
            format!("block {tag}: {line:?}")
        });
    }
}

/// Whether a block's token line and, above it, its header's lines are
/// on the grid as they were read: the header ending on the nearest
/// line above the token that reads as its echo (the line a prompt's
/// first line, printed by a command, is never). A header whose first
/// line was erased has nothing to be read by.
fn whole(lines: &[(i64, String)], seen: &Seen) -> bool {
    let (Some(token), Some(echo)) = (&seen.token, seen.header.last()) else {
        return false;
    };
    let texts: Vec<&String> = lines.iter().map(|(_, text)| text).collect();
    let mut at_token = (0..texts.len()).filter(|&i| texts[i] == token);
    let (Some(at), None, false) = (at_token.next(), at_token.next(), seen.first.is_empty()) else {
        return false;
    };
    let Some(at_echo) = (0..at).rev().find(|&i| texts[i] == echo) else {
        return false;
    };
    let Some(start) = (at_echo + 1).checked_sub(seen.header.len()) else {
        return false;
    };
    texts[start..=at_echo]
        .iter()
        .copied()
        .eq(seen.header.iter())
}

/// The grid and the spans, for a rule broken.
fn picture(state: &TerminalState) -> String {
    let history = state.term.grid().history_size();
    let cursor = state.term.grid().cursor.point;
    let rows: Vec<String> = (-num::i64_from_usize(history)..num::i64_from_usize(state.rows))
        .map(|row| {
            let wraps = if state.row_wraps(row) { '+' } else { ' ' };
            format!(
                "{row:>5}{wraps} {:?}",
                state.row_text(num::i32_from_i64(row))
            )
        })
        .collect();
    let spans: Vec<String> = state
        .tracker
        .entries()
        .map(|entry| {
            format!(
                "span {:?} exit {:?}",
                rows_of(state, entry),
                entry.span.exit_code
            )
        })
        .collect();
    let at = (cursor.line.0, cursor.column.0);
    format!(
        "{} columns, cursor at {at:?}\n{}\n{}",
        state.cols,
        rows.join("\n"),
        spans.join("\n")
    )
}
