use std::fmt::{self, Debug, Formatter};

use flux_complete::{Around, Asked, Edit, Found, Look, asked};

// The Tabs pressed in one pane's box: what is to be looked up for the last
// one, and what the answer makes of the line. It holds no line of its own,
// looks nothing up, and keeps nothing that was found: a folder is quick to
// list, and a list that is kept lacks a file made since.
#[derive(Debug, Default)]
pub(crate) struct Completing {
    last_number: u64,
    // The Tab that has no answer yet.
    waits: Option<Waits>,
    is_to_ask: bool,
}

// What an answer is for: by the time it comes the line may be another, and so
// may what its word is looked up by, as in another folder.
struct Waits {
    number: u64,
    text: String,
    caret: usize,
    look: Look,
}

impl Debug for Waits {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Waits")
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

// The box as a Tab finds it, and the folders a path in it may be named from.
#[derive(Clone, Copy)]
pub(crate) struct BoxAtTab<'a> {
    pub(crate) text: &'a str,
    pub(crate) caret: usize,
    pub(crate) around: &'a Around,
}

impl Completing {
    // The edit, where nothing is to be looked up for it. Else it is asked for:
    // again, as the same question, by a second Tab at the same line.
    pub(crate) fn press(&mut self, at: BoxAtTab<'_>) -> Option<Edit> {
        let word = word(at)?;
        let slash = word.slash();
        if slash.is_some() {
            self.drop_the_question();
            return slash;
        }
        if !self
            .waits
            .as_ref()
            .is_some_and(|waits| waits.is_for(at, &word))
        {
            self.last_number += 1;
            self.waits = Some(Waits {
                number: self.last_number,
                text: at.text.to_owned(),
                caret: at.caret,
                look: word.look().clone(),
            });
        }
        self.is_to_ask = true;
        None
    }

    // Once a Tab.
    pub(crate) fn question(&mut self) -> Option<(u64, Look)> {
        let is_to_ask = std::mem::take(&mut self.is_to_ask);
        let waits = self.waits.as_ref().filter(|_| is_to_ask);
        waits.map(|waits| (waits.number, waits.look.clone()))
    }

    // An answer is for the last question and no other, and the edit for the
    // line as it was.
    pub(crate) fn hears(
        &mut self,
        number: u64,
        found: Option<&Found>,
        at: BoxAtTab<'_>,
    ) -> Option<Edit> {
        let Some(waits) = self.waits.take_if(|waits| waits.number == number) else {
            log::debug!("an answer came to a Tab that waits no more, and is dropped");
            return None;
        };
        let word = word(at).filter(|word| waits.is_for(at, word))?;
        let fits = word.fits(found?)?;
        word.at_once(&fits)
    }

    // Anything else was typed, a command ran, or the keys went elsewhere: an
    // answer that comes now is late.
    pub(crate) fn drop_the_question(&mut self) {
        self.waits = None;
        self.is_to_ask = false;
    }
}

impl Waits {
    fn is_for(&self, at: BoxAtTab<'_>, word: &Asked) -> bool {
        self.text == at.text && self.caret == at.caret && self.look == *word.look()
    }
}

fn word(at: BoxAtTab<'_>) -> Option<Asked> {
    asked(at.text, at.caret, at.around)
        .inspect_err(|why| log::debug!("a Tab completes nothing: {why}"))
        .ok()
}
