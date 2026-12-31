use flux_paneframe::ProgramSays;

use super::Record;
use crate::clipboard::base64;
use crate::constants::{
    PERCENT_MOST, STATUS_CLEAR, STATUS_ID_DEPTH_MOST, STATUS_ID_MOST, STATUS_ID_PART_MOST,
    STATUS_KEY_MOST, STATUS_WORDS_MOST, STATUS_WORDS_MOST_ENCODED,
};
use crate::words;

// A report that is void as a whole: something in it was over a limit, or
// was not what it had to be.
pub(super) struct Void;

// One report as its sequence gave it: `key=value` pairs with `:` between
// them. Of the keys the protocol has, Flux reads the state, the id, how
// far the work has got and the line of what goes on. What a program calls
// itself is not read: nothing shows it yet.
pub(super) enum Report {
    Says { id: String, record: Record },
    Clear { id: String },
    // It names no state Flux knows.
    Nothing,
}

impl Report {
    pub(super) fn read(body: &str) -> Result<Self, Void> {
        let mut id = "";
        // The last one wins, as for every key.
        let mut state = None;
        let (mut done, mut doing) = (None, None);
        for pair in body.split(':') {
            // A pair with no `=`, or a key that is not lower-case letters,
            // is passed over, and the rest of the report stands.
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            if key.len() > STATUS_KEY_MOST {
                return Err(Void);
            }
            match key {
                // A report for a record Flux cannot name must not land on
                // another.
                "id" if is_well_formed(value) => id = value,
                "id" => return Err(Void),
                "state" => state = Some(value),
                "progress" => done = percent(value),
                // Text that is too long, does not decode or is more than
                // a line of plain text voids the whole report: the old
                // Flux's.
                "msg" => doing = Some(words(value).ok_or(Void)?).filter(|line| !line.is_empty()),
                _ => {}
            }
        }
        let id = id.to_owned();
        Ok(match state {
            Some(STATUS_CLEAR) => Self::Clear { id },
            Some(word) => named(word).map_or(Self::Nothing, |says| Self::Says {
                id,
                record: Record {
                    says,
                    done,
                    doing: doing.map(|line| line.into_bytes().into()),
                },
            }),
            None => Self::Nothing,
        })
    }
}

fn named(word: &str) -> Option<ProgramSays> {
    match word {
        "idle" => Some(ProgramSays::Idle),
        "working" => Some(ProgramSays::Working),
        "done" => Some(ProgramSays::Done),
        "blocked" => Some(ProgramSays::Blocked),
        "error" => Some(ProgramSays::Error),
        _ => None,
    }
}

// Of a hundred. More, or what is no number, is no word of how far.
fn percent(value: &str) -> Option<u8> {
    let is_a_number = !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit());
    let done = value.parse::<u8>().ok().filter(|_| is_a_number)?;
    (done <= PERCENT_MOST).then_some(done)
}

// The line of what goes on, out of its base64.
fn words(encoded: &str) -> Option<String> {
    if encoded.len() > STATUS_WORDS_MOST_ENCODED {
        return None;
    }
    let bytes = base64(encoded.as_bytes())?;
    if bytes.len() > STATUS_WORDS_MOST {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    words::is_a_plain_line(&text).then(|| words::shown(&text))
}

// A byte a part of an id may hold.
fn is_of_a_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"_.+-".contains(&byte)
}

fn is_well_formed(id: &str) -> bool {
    id.len() <= STATUS_ID_MOST
        && id.split('/').count() <= STATUS_ID_DEPTH_MOST
        && id.split('/').all(|part| {
            !part.is_empty() && part.len() <= STATUS_ID_PART_MOST && part.bytes().all(is_of_a_name)
        })
}
