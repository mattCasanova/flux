use std::cmp::Reverse;

use crate::constants::Action;
use crate::constants::find::{
    IN_A_ROW, LABEL_END, LABEL_START, MATCH, POINTS_PER_LETTER, WORD_START,
};

// How near a label is to what was typed: one with the letters in the
// order typed is before every one that has only the words, in any
// order. The old Flux's two ways to be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank {
    is_in_order: bool,
    points: i32,
}

// The actions a person may pick by name whose labels what was typed
// finds, the nearest first; with nothing typed, all of them as the
// table has them. The palette is not among them: it is where they are
// picked.
#[must_use]
pub fn found(typed: &str) -> Vec<Action> {
    let all = Action::ALL
        .iter()
        .copied()
        .filter(|action| *action != Action::CommandPalette);
    if typed.trim().is_empty() {
        return all.collect();
    }
    let mut ranked: Vec<(Reverse<Rank>, usize, Action)> = all
        .enumerate()
        .filter_map(|(nth, action)| Some((Reverse(rank(typed, action.label())?), nth, action)))
        .collect();
    ranked.sort_by_key(|(rank, nth, _)| (*rank, *nth));
    ranked.into_iter().map(|(_, _, action)| action).collect()
}

// None where the label is not found. Each word typed must be in it,
// with letters of its own (`theme change` finds "Change theme").
#[must_use]
pub fn rank(typed: &str, label: &str) -> Option<Rank> {
    if let Some(points) = score(typed, label) {
        return Some(Rank {
            is_in_order: true,
            points,
        });
    }
    if !words_fit_apart(typed, label) {
        return None;
    }
    let words: Option<i32> = typed
        .split_whitespace()
        .map(|word| score(word, label))
        .sum();
    words.map(|points| Rank {
        is_in_order: false,
        points,
    })
}

// Every letter typed must be in the label in that order, whatever its
// case, spaces left out. The best way to lay them on the label counts,
// not the leftmost: `tab` in "Next tab" is the word, not the `t` of
// "Next".
fn score(typed: &str, label: &str) -> Option<i32> {
    let label: Vec<char> = label.to_lowercase().chars().collect();
    let lowered = typed.to_lowercase();
    let mut letters = lowered.chars().filter(|letter| !letter.is_whitespace());
    let long = i32::try_from(label.len()).unwrap_or(i32::MAX);
    let finish = |points: i32| {
        points
            .saturating_mul(POINTS_PER_LETTER)
            .saturating_sub(long)
    };
    let Some(first) = letters.next() else {
        return Some(finish(0));
    };
    let worth = worth_at_each(&label);
    // The best with the letter last looked for at each place.
    let mut best: Vec<Option<i32>> = label
        .iter()
        .zip(&worth)
        .map(|(letter, worth)| (*letter == first).then_some(*worth))
        .collect();
    for wanted in letters {
        let mut before: Option<i32> = None;
        let mut left: Option<i32> = None;
        best = label
            .iter()
            .zip(&worth)
            .zip(&best)
            .map(|((letter, worth), here)| {
                before = before.max(left);
                let beside = left.map(|points| points + IN_A_ROW);
                left = *here;
                if *letter != wanted {
                    return None;
                }
                before.max(beside).map(|points| points + worth)
            })
            .collect();
    }
    let last = label.len().checked_sub(1)?;
    best.into_iter()
        .enumerate()
        .filter_map(|(at, points)| Some(points? + if at == last { LABEL_END } else { 0_i32 }))
        .max()
        .map(finish)
}

fn worth_at_each(label: &[char]) -> Vec<i32> {
    let mut before: Option<char> = None;
    label
        .iter()
        .map(|letter| {
            MATCH
                + match before.replace(*letter) {
                    None => WORD_START + LABEL_START,
                    Some(' ') => WORD_START,
                    Some(_) => 0_i32,
                }
        })
        .collect()
}

// The longest word is laid first, each on the first letters left that
// spell it. A cleverer laying might fit a query this turns down: it
// errs to not finding.
fn words_fit_apart(typed: &str, label: &str) -> bool {
    let label: Vec<char> = label.to_lowercase().chars().collect();
    let lowered = typed.to_lowercase();
    let mut words: Vec<&str> = lowered.split_whitespace().collect();
    words.sort_by_key(|word| Reverse(word.chars().count()));
    let mut taken = vec![false; label.len()];
    words.iter().all(|word| {
        let mut free = label
            .iter()
            .zip(taken.iter_mut())
            .filter(|(_, is_taken)| !**is_taken);
        word.chars().all(|wanted| {
            free.by_ref()
                .find(|(letter, _)| **letter == wanted)
                .map(|(_, is_taken)| *is_taken = true)
                .is_some()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::score;

    #[test]
    fn every_letter_must_be_there_in_order() {
        assert!(score("sr", "Split right").is_some());
        assert!(score("SPLIT", "split down").is_some());
        assert!(score("new tab", "New tab").is_some(), "spaces are left out");
        assert_eq!(score("tils", "Split right"), None);
        assert_eq!(score("splitx", "Split right"), None);
        assert_eq!(score("x", ""), None);
        assert!(score("", "").is_some());
    }

    #[test]
    fn the_best_laying_counts_not_the_leftmost() {
        assert_eq!(score("tab", "Next tab"), score("tab", "Pick tab"));
        assert!(score("tab", "Next tab") > score("tab", "Text grab"));
        assert!(score("copy", "Copy") > score("copy", "Copy last block output"));
    }
}
