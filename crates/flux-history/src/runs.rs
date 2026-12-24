use std::collections::{BTreeMap, HashMap};

use crate::constants::SAME_RUN;
use crate::entry::Entry;

// When each command ran, for the notes of one file to be found again in the
// other's: each is matched once.
#[derive(Clone, Default)]
pub(crate) struct Runs(HashMap<String, BTreeMap<u64, usize>>);

impl Runs {
    pub(crate) fn note(&mut self, words: String, at: u64) {
        let times = self.0.entry(words).or_default();
        *times.entry(at).or_default() += 1;
    }

    // True where one was noted within a moment of then: it is struck off.
    pub(crate) fn strike(&mut self, words: &str, at: u64) -> bool {
        let Some(times) = self.0.get_mut(words) else {
            return false;
        };
        let near = at.saturating_sub(SAME_RUN)..=at.saturating_add(SAME_RUN);
        let Some((&found, count)) = times.range_mut(near).next() else {
            return false;
        };
        *count -= 1;
        if *count == 0 {
            times.remove(&found);
        }
        if times.is_empty() {
            self.0.remove(words);
        }
        true
    }

    pub(crate) fn of<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> Self {
        let mut runs = Self::default();
        for entry in entries {
            if let Some(at) = entry.at() {
                runs.note(entry.words(), at);
            }
        }
        runs
    }
}
