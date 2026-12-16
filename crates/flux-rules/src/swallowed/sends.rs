//! (c) A send on a channel whose result is thrown away.

use crate::arms;
use crate::known::Found;
use crate::source::SourceFile;

use super::is_dropped;

/// What may follow a send to throw its result away.
const THROWN_AFTER: [&str; 6] = [
    ".ok()",
    ".unwrap_or(())",
    ".unwrap_or_default()",
    ".is_err(){}",
    ".is_ok(){}",
    ".is_err();",
];

/// The call the place `at` is an argument of: where its `(` is.
/// `None` when `at` is in no call of its statement.
fn call_around(text: &str, at: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (place, byte) in text
        .bytes()
        .enumerate()
        .take(at)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        match byte {
            b')' => depth += 1,
            b'(' if depth == 0 => return Some(place),
            b'(' => depth -= 1,
            b';' | b'{' | b'}' if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// Whether the statement that starts with `head` binds what follows
/// to a name that is never read: `let _ =`, `let _sent =`,
/// `let _: T =`, `_ =`.
fn binds_to_nothing(head: &str) -> bool {
    let Some(binding) = head.strip_prefix("let ") else {
        return head.starts_with("_=");
    };
    let name = binding.split(['=', ':']).next().unwrap_or("");
    binding.contains('=') && is_dropped(name)
}

/// Whether the result of the send whose `(` is at `open` is thrown
/// away, wherever in its statement the send is.
fn thrown_away(file: &SourceFile, open: usize) -> bool {
    let code = &file.squeezed;
    let text = code.text();
    let after = code
        .closing(open)
        .map_or("", |close| code.slice(close + 1..text.len()));
    let around = call_around(text, open).map(|call| text.get(..call).unwrap_or(""));
    THROWN_AFTER.iter().any(|thrown| after.starts_with(thrown))
        || around.is_some_and(|before| before.ends_with("drop"))
        || binds_to_nothing(arms::head(text, open))
}

/// The sends on a channel in the file's shipped code whose result
/// is thrown away: `drop(tx.send(x))`, `let _ = tx.send(x)`,
/// `tx.send(x).ok()`, and their other spellings.
pub(super) fn dropped_sends(file: &SourceFile) -> Vec<Found> {
    let text = file.squeezed.text();
    let mut found: Vec<usize> = [".send(", ".try_send("]
        .iter()
        .flat_map(|send| text.match_indices(send).map(|(at, _)| at + send.len() - 1))
        .filter(|open| !file.in_tests(*open))
        .filter(|open| thrown_away(file, *open))
        .collect();
    found.sort_unstable();
    let what = "a send whose failure is thrown away";
    found
        .into_iter()
        .map(|at| Found::at(file, at, what))
        .collect()
}
