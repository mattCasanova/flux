use std::collections::HashMap;
use std::mem;
use std::path::PathBuf;
use std::sync::Arc;

use flux_complete::Around;
use flux_history::History;
use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};
use flux_views::{InputBox, Painted};

use crate::coloring::{Coloring, Known, Names, coloring};
use crate::constants::MOST_PATHS_KNOWN;
use crate::paths::PathsFound;

// What a pane's box shows beside what is typed in it, and is no part of that:
// its colors, and in gray the rest of a command run before. Both are worked out
// after each change, and again only where what they come of is another.
#[derive(Default)]
pub(crate) struct Beside {
    names: Option<Arc<Names>>,
    there: HashMap<PathBuf, bool>,
    painted: Vec<Painted>,
    painted_of: Option<PaintedOf>,
    to_ask: Vec<PathBuf>,
    offered: Option<String>,
    // The text, and the history's end then.
    offered_of: Option<(String, usize)>,
}

#[derive(PartialEq, Eq)]
struct PaintedOf {
    text: String,
    caret: usize,
    around: Around,
    // `[input] color`: off, nothing is painted.
    colored: bool,
}

// All of it is what a person typed, or may.
impl std::fmt::Debug for Beside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("hidden")
    }
}

impl Beside {
    pub(crate) fn names_are(&mut self, said: &[u8]) {
        self.names = Some(Arc::new(Names::of(said)));
        self.painted_of = None;
    }

    // None until the shell has said them.
    pub(crate) fn names(&self) -> Option<impl Iterator<Item = &str>> {
        self.names.as_deref().map(Names::all)
    }

    pub(crate) fn painted(&self) -> &[Painted] {
        &self.painted
    }

    pub(crate) fn offered(&self) -> Option<&str> {
        self.offered.as_deref()
    }

    // Right and End take all that is offered after the text, and Right with Alt
    // a word of it: the old Flux's keys.
    pub(crate) fn taken_by(&self, key: &KeyInput, held: Modifiers) -> Option<&str> {
        let offered = self.offered()?;
        if key.press != Press::Pressed {
            return None;
        }
        let alt = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let is_plain = held == Modifiers::default();
        match key.logical {
            Key::Named(NamedKey::ArrowRight | NamedKey::End) if is_plain => Some(offered),
            Key::Named(NamedKey::ArrowRight) if held == alt => Some(next_word(offered)),
            _ => None,
        }
    }

    // True when either is another than it was. Nothing is offered over a menu,
    // whose keys would take it.
    pub(crate) fn look(
        &mut self,
        input_box: &InputBox,
        around: &Around,
        history: Option<&History>,
        colored: bool,
    ) -> bool {
        let is_painted = self.paint(input_box, around, colored);
        self.offer(input_box, history) || is_painted
    }

    fn paint(&mut self, input_box: &InputBox, around: &Around, colored: bool) -> bool {
        let (text, caret) = (input_box.text(), input_box.caret());
        let is_the_same = self.painted_of.as_ref().is_some_and(|of| {
            of.caret == caret && of.text == text && of.around == *around && of.colored == colored
        });
        if is_the_same {
            return false;
        }
        if !colored {
            // The disk is asked nothing for a line that is not colored.
            self.to_ask.clear();
            self.painted_of = None;
            return !mem::take(&mut self.painted).is_empty();
        }
        // What was there may have gone by the next line.
        if text.is_empty() || self.there.len() > MOST_PATHS_KNOWN {
            self.there.clear();
        }
        let Coloring { painted, unknown } = coloring(
            text,
            caret,
            Known {
                names: self.names.as_deref(),
                around,
                there: &self.there,
            },
        );
        self.to_ask = unknown;
        self.painted_of = Some(PaintedOf {
            text: text.to_owned(),
            caret,
            around: around.clone(),
            colored,
        });
        mem::replace(&mut self.painted, painted) != self.painted
    }

    fn offer(&mut self, input_box: &InputBox, history: Option<&History>) -> bool {
        let Some(history) = history.filter(|_| input_box.may_be_offered()) else {
            self.offered_of = None;
            return self.offered.take().is_some();
        };
        let (text, end) = (input_box.text(), history.end());
        let is_the_same = self
            .offered_of
            .as_ref()
            .is_some_and(|(of, then)| of == text && *then == end);
        if is_the_same {
            return false;
        }
        self.offered_of = Some((text.to_owned(), end));
        let rest = history.rest_of(text, |rest| input_box.takes(rest));
        let rest = rest.map(str::to_owned);
        mem::replace(&mut self.offered, rest) != self.offered
    }

    // Each path is asked for once.
    pub(crate) fn takes_what_to_ask(&mut self) -> Vec<PathBuf> {
        mem::take(&mut self.to_ask)
    }

    // The colors are looked at anew after it, as after any change.
    pub(crate) fn hears(&mut self, found: PathsFound) {
        let PathsFound { asked, there } = found;
        self.there.extend(asked.paths.into_iter().zip(there));
        self.painted_of = None;
    }
}

// Of what is offered, its next word: the blanks before it, and up to the blank
// after it. A line's end is by itself, and no word goes on over one.
fn next_word(offered: &str) -> &str {
    if offered.starts_with('\n') {
        return offered.get(..1).unwrap_or(offered);
    }
    let word = offered.trim_start_matches(|one: char| one.is_whitespace() && one != '\n');
    let ahead = offered.len() - word.len();
    let end = word.find(char::is_whitespace).unwrap_or(word.len());
    offered.get(..ahead + end).unwrap_or(offered)
}

#[cfg(test)]
mod tests {
    use super::next_word;

    #[test]
    fn a_word_is_taken_with_the_blanks_before_it_and_a_lines_end_by_itself() {
        for (offered, word) in [
            ("tatus -sb", "tatus"),
            (" -sb x", " -sb"),
            ("  x", "  x"),
            ("\ndone", "\n"),
            (" do\nx", " do"),
            (" \nx", " "),
        ] {
            assert_eq!(next_word(offered), word, "{offered:?}");
        }
    }
}
