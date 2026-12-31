use flux_paneframe::ProgramNotice;
use flux_screenbuffer::OSC_BETWEEN_PARTS;

use crate::constants::{
    CONEMU, CONEMU_COMMANDS, NOTICE_MOST, NOTICE_TITLE_MOST, RXVT, RXVT_NOTIFY,
};
use crate::words::as_a_plain_line;

// The notices the programs in a pane put up for the person: iTerm's
// `OSC 9 ; words`, and rxvt's `OSC 777 ; notify ; title ; words`, which
// Ghostty and WezTerm read too. How many there have been, and the last.
//
// `OSC 9` is two things, told apart as Ghostty tells them: with a number
// up to twelve after the 9, and then a `;` or the end, it is one of
// ConEmu's commands and no notice (`progress.rs` reads the one of them
// Flux does).
//
// The words are a program's and are trusted with nothing: they are made
// one line of plain text of a set length here, are never written back, and
// are kept out of the log by what holds them.
#[derive(Debug, Default)]
pub(crate) struct Notices {
    count: u64,
    last: Option<ProgramNotice>,
}

impl Notices {
    pub(crate) fn hear(&mut self, payload: &[u8]) {
        if let Some(notice) = read(payload) {
            self.count = self.count.saturating_add(1);
            self.last = Some(notice);
        }
    }

    pub(crate) fn said(&self) -> (u64, Option<ProgramNotice>) {
        (self.count, self.last.clone())
    }
}

// None for an OSC that is no notice, and for one with no words that show.
fn read(payload: &[u8]) -> Option<ProgramNotice> {
    let (kind, rest) = parted(payload)?;
    let (title, body) = if kind == CONEMU.as_bytes() {
        if is_conemu(rest) {
            return None;
        }
        (&[][..], rest)
    } else if kind == RXVT.as_bytes() {
        let (notify, words) = parted(rest)?;
        if notify != RXVT_NOTIFY.as_bytes() {
            return None;
        }
        // With one part alone, that is the words.
        parted(words).unwrap_or((&[], words))
    } else {
        return None;
    };
    let title = as_a_plain_line(title, NOTICE_TITLE_MOST);
    let body = as_a_plain_line(body, NOTICE_MOST);
    let hidden = |line: String| line.into_bytes().into();
    match (title.is_empty(), body.is_empty()) {
        (true, true) => None,
        // A title alone is all there is to say.
        (false, true) => Some(ProgramNotice {
            title: None,
            body: hidden(title),
        }),
        (no_title, false) => Some(ProgramNotice {
            title: (!no_title).then(|| hidden(title)),
            body: hidden(body),
        }),
    }
}

// What is before the first `;` and all that is after it.
fn parted(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = bytes.iter().position(|byte| *byte == OSC_BETWEEN_PARTS)?;
    let (before, after) = bytes.split_at(at);
    Some((before, after.get(1..)?))
}

// What follows `9;` in one of ConEmu's commands: its number, and then the
// end or a `;`.
fn is_conemu(rest: &[u8]) -> bool {
    let number = rest.split(|byte| *byte == OSC_BETWEEN_PARTS).next();
    let digits = number.and_then(|number| str::from_utf8(number).ok());
    let command = digits.and_then(|digits| digits.parse::<u8>().ok());
    let is_digits = number.is_some_and(|number| number.iter().all(u8::is_ascii_digit));
    is_digits && command.is_some_and(|command| (1..=CONEMU_COMMANDS).contains(&command))
}
