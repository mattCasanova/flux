//! Reading one report: the `key=value` pairs of a status sequence,
//! each checked and capped, with its text decoded and disarmed.

use super::{Kind, Record, State};

/// Limits on single values, in bytes: encoded and decoded text, the
/// program's name, an id and each part of it.
const MSG: (usize, usize) = (2732, 2048);
const TITLE: (usize, usize) = (256, 192);
const KEY_MOST: usize = 16;
const APP_MOST: usize = 32;
const ID_MOST: usize = 128;
const ID_PART_MOST: usize = 32;
const ID_DEPTH_MOST: usize = 8;

/// A report that is void as a whole: something in it was over a
/// limit, or was not what it had to be.
pub(super) struct Void;

/// One report as its sequence gave it, not yet among the records.
pub(super) struct Report {
    /// The state it names, if it names one Flux knows.
    pub(super) state: Option<State>,
    /// It said `state=clear`.
    pub(super) clear: bool,
    /// The record it is for (`""` is the program itself).
    pub(super) id: String,
    /// The rest of what it said; `state` here is not yet set.
    pub(super) record: Record,
}

impl Report {
    /// Read a report from the body of its sequence: `key=value`
    /// pairs with `:` between them.
    pub(super) fn read(body: &str) -> Result<Self, Void> {
        let mut report = Self {
            state: None,
            clear: false,
            id: String::new(),
            record: Record {
                state: State::Idle,
                kind: None,
                progress: None,
                app: None,
                title: None,
                msg: None,
            },
        };
        for pair in body.split(':') {
            // A pair with no `=`, or a key that is not lower-case
            // letters, is passed over; the rest of the report stands.
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim(), value.trim());
            // Over a limit, the whole report is void.
            if key.len() > KEY_MOST {
                return Err(Void);
            }
            if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase()) {
                continue;
            }
            if !value.bytes().all(value_byte) {
                // A report meant for a record Flux cannot name must
                // not land on another.
                if key == "id" {
                    return Err(Void);
                }
                continue;
            }
            report.set(key, value)?;
        }
        Ok(report)
    }

    /// Take one pair into the report. A key Flux does not know is
    /// passed over.
    fn set(&mut self, key: &str, value: &str) -> Result<(), Void> {
        match key {
            // The last one wins, as for every key.
            "state" => {
                self.clear = value == "clear";
                self.state = state_named(value);
            }
            "id" => {
                if !id_is_well_formed(value) {
                    return Err(Void);
                }
                self.id = value.to_string();
            }
            "kind" => self.record.kind = kind_named(value),
            "progress" => {
                self.record.progress = value.parse::<u8>().ok().filter(|n| *n <= 100);
            }
            "app" => {
                self.record.app =
                    (!value.is_empty() && value.len() <= APP_MOST && value.bytes().all(name_byte))
                        .then(|| value.to_string());
            }
            // Text that is too long, does not decode, or holds a
            // control character voids the whole report.
            // A label of nothing that shows is no label.
            "title" => self.record.title = shown(text(value, TITLE).ok_or(Void)?),
            "msg" => self.record.msg = shown(text(value, MSG).ok_or(Void)?),
            _ => {}
        }
        Ok(())
    }
}

/// The text, if there is any of it.
fn shown(text: String) -> Option<String> {
    Some(text).filter(|text| !text.is_empty())
}

/// The state a report's word names.
fn state_named(word: &str) -> Option<State> {
    match word {
        "idle" => Some(State::Idle),
        "working" => Some(State::Working),
        "done" => Some(State::Done),
        "blocked" => Some(State::Blocked),
        "error" => Some(State::Error),
        _ => None,
    }
}

/// The kind of block a report's word names.
fn kind_named(word: &str) -> Option<Kind> {
    match word {
        "permission" => Some(Kind::Permission),
        "question" => Some(Kind::Question),
        "auth" => Some(Kind::Auth),
        _ => None,
    }
}

/// A byte a value may hold. `:` and `;` are not among them, so
/// nothing needs escaping.
fn value_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_.,+/=-".contains(&b)
}

/// A byte a name (an app, a part of an id) may hold.
fn name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_.+-".contains(&b)
}

fn id_is_well_formed(id: &str) -> bool {
    id.len() <= ID_MOST
        && id.split('/').count() <= ID_DEPTH_MOST
        && id.split('/').all(|part| {
            !part.is_empty() && part.len() <= ID_PART_MOST && part.bytes().all(name_byte)
        })
}

/// Base64 text within its limits (encoded, decoded), as plain text to
/// show: `None` if it is too long, does not decode, is not UTF-8, or
/// holds a control character. Marks that reorder or hide text
/// (direction overrides, zero-width characters) are dropped: the text
/// is shown beside Flux's own words and must not pass for them.
fn text(encoded: &str, (most_encoded, most_decoded): (usize, usize)) -> Option<String> {
    if encoded.len() > most_encoded {
        return None;
    }
    let bytes = base64(encoded)?;
    if bytes.len() > most_decoded {
        return None;
    }
    let text = String::from_utf8(bytes).ok()?;
    // One line of plain text: a control character or a line break
    // of any kind voids it.
    if text
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
    {
        return None;
    }
    let shown: String = text.chars().filter(|c| !unseen(*c)).collect();
    Some(shown.trim().to_string())
}

/// A character that draws nothing, or changes how its neighbors are
/// drawn or ordered: direction marks and overrides, zero-width and
/// filler characters, variation selectors, tags.
const fn unseen(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{034F}'
            | '\u{061C}'
            | '\u{115F}'..='\u{1160}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Standard base64, padding optional.
pub(crate) fn base64(encoded: &str) -> Option<Vec<u8>> {
    let digits = encoded.trim_end_matches('=');
    if encoded.len() - digits.len() > 2 || digits.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    let (mut held, mut bits) = (0u32, 0u32);
    for byte in digits.bytes() {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            // `held` keeps fewer than `bits` bits between digits, so
            // what is left above the low `bits` is one byte. Were it
            // ever more, the text is refused rather than a wrong
            // byte written.
            out.push(u8::try_from(held >> bits).ok()?);
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}
