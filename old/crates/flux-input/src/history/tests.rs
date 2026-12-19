//! Tests of the history, by whose commands they are about, and
//! what they share.

use super::*;

mod own;
mod shell;
mod suggestion;

pub(super) fn commands(history: &CommandHistory) -> Vec<(String, Option<u64>)> {
    (history.first()..history.end())
        .map(|i| (history.get(i).unwrap(), history.at(i)))
        .collect()
}

pub(super) fn ran(command: &str, at: Option<u64>) -> (String, Option<u64>) {
    (command.to_string(), at)
}
