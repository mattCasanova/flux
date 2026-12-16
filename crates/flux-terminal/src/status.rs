//! Program status: what the program in a pane says it is doing.
//!
//! The Program Status Protocol (OSC 7501, revision 0.4) lets a program
//! tell its terminal "working", "blocked on a question", "done". A
//! program first asks whether the terminal listens (`OSC 7501 ; ?`);
//! one that does answers, and from then on gets reports like
//! `OSC 7501 ; state=blocked : kind=permission`. Claude Code speaks
//! it; nothing in it is Claude's own.
//!
//! This file is the protocol and nothing else: bytes in, records out.
//! Every report replaces its record whole. Records are named by `id`
//! (`a/b` sits under `a`); the one with no id is the program itself.
//! What comes in is another program's text and is trusted with
//! nothing: sizes are capped, text with control characters is
//! refused, and nothing here ever writes back but the one answer to
//! the question.

use std::collections::BTreeMap;

/// The longest a whole sequence may be, and the most records kept.
const MOST_BYTES: usize = 4096;
const MOST_RECORDS: usize = 256;
/// Limits on single values, in bytes: encoded and decoded text, the
/// program's name, an id and each part of it.
const MSG: (usize, usize) = (2732, 2048);
const TITLE: (usize, usize) = (256, 192);
const KEY_MOST: usize = 16;
const APP_MOST: usize = 32;
const ID_MOST: usize = 128;
const ID_PART_MOST: usize = 32;
const ID_DEPTH_MOST: usize = 8;

/// What Flux writes back when asked whether it listens: the states
/// and kinds it understands.
pub const ANSWER: &str =
    "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";

/// What a program says it is doing. In order of how much it wants
/// the person: nothing, finished, failed, at work, stopped for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Nothing going on.
    Idle,
    /// It finished what it was doing.
    Done,
    /// It stopped on a failure.
    Error,
    /// It is at work.
    Working,
    /// It has stopped for the person; [`Kind`] says why.
    Blocked,
}

/// Why a blocked program is blocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It wants leave to do something.
    Permission,
    /// It has asked the person a question.
    Question,
    /// It needs the person to sign in.
    Auth,
}

/// One report, as last made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// What the program said it is doing.
    pub state: State,
    /// Only with [`State::Blocked`].
    pub kind: Option<Kind>,
    /// 0 to 100; only with working or blocked.
    pub progress: Option<u8>,
    /// The program's short name (`claude-code`): not a label.
    pub app: Option<String>,
    /// A label, and a line of what is going on. Plain text.
    pub title: Option<String>,
    /// A line of what is going on. Plain text.
    pub msg: Option<String>,
}

/// What a sequence turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// The question: answer it with [`ANSWER`].
    Question,
    /// A report that changed the records.
    Report,
    /// Nothing Flux can use; nothing changed.
    Nothing,
}

/// A pane's records, by id (`""` is the program itself).
#[derive(Debug, Default)]
pub struct Records {
    by_id: BTreeMap<String, (Record, u64)>,
    /// Counts reports, to know which record is the stalest.
    reports: u64,
}

/// The records of a pane in one glance: its most pressing state, and
/// the words that go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The most pressing state among the records.
    pub state: State,
    /// From the record that state came from (the program's own first).
    pub kind: Option<Kind>,
    /// The line of what is going on, from that same record.
    pub msg: Option<String>,
    /// How far along, 0 to 100, from that same record.
    pub progress: Option<u8>,
    /// The program's own label and name, if it gave them.
    pub title: Option<String>,
    /// The program's short name (`claude-code`): from its own record,
    /// or else from the record the state came from.
    pub app: Option<String>,
    /// Records under the program's own (an agent's helpers): how many
    /// are working or blocked, and how many there are.
    pub busy_under: usize,
    /// How many records there are under the program's own.
    pub under: usize,
}

impl Records {
    /// Take in the body of one sequence: what follows `OSC 7501 ;`.
    pub fn hear(&mut self, body: &[u8]) -> Heard {
        if body.len() > MOST_BYTES {
            return Heard::Nothing;
        }
        let Ok(body) = std::str::from_utf8(body) else {
            return Heard::Nothing;
        };
        if body.trim() == "?" {
            return Heard::Question;
        }
        let Ok(report) = Report::read(body) else {
            return Heard::Nothing;
        };
        if report.clear {
            self.clear(&report.id)
        } else {
            self.keep(report)
        }
    }

    /// Drop the record named and all under it; with no id, all.
    fn clear(&mut self, id: &str) -> Heard {
        let under = format!("{id}/");
        let before = self.by_id.len();
        self.by_id
            .retain(|key, _| !(id.is_empty() || key.as_str() == id || key.starts_with(&under)));
        if self.by_id.len() == before {
            Heard::Nothing
        } else {
            Heard::Report
        }
    }

    /// Put a report's record in place of the one with its id; a
    /// report that names no state is nothing. Over the most records
    /// kept, the stalest go.
    fn keep(&mut self, report: Report) -> Heard {
        let Report {
            state: Some(state),
            id,
            mut record,
            ..
        } = report
        else {
            return Heard::Nothing;
        };
        record.state = state;
        if state != State::Blocked {
            record.kind = None;
        }
        if !matches!(state, State::Working | State::Blocked) {
            record.progress = None;
        }
        self.reports += 1;
        self.by_id.insert(id, (record, self.reports));
        while self.by_id.len() > MOST_RECORDS {
            let stalest = self
                .by_id
                .iter()
                .min_by_key(|(_, (_, at))| *at)
                .map(|(id, _)| id.clone());
            match stalest {
                Some(id) => self.by_id.remove(&id),
                None => break,
            };
        }
        Heard::Report
    }

    /// The program is gone, or the shell is back at its prompt:
    /// nothing it said stands. True if there was anything.
    pub fn forget(&mut self) -> bool {
        let had = !self.by_id.is_empty();
        self.by_id.clear();
        had
    }

    /// The records in one glance; `None` when there are none.
    #[must_use]
    pub fn summary(&self) -> Option<Summary> {
        // The most pressing state; among equals, the program's own
        // record (the empty id sorts first).
        let (_, (lead, _)) = self
            .by_id
            .iter()
            .rev()
            .max_by_key(|(_, (record, _))| record.state)?;
        let own = self.by_id.get("").map(|(record, _)| record);
        let under = self.by_id.keys().filter(|id| !id.is_empty());
        Some(Summary {
            state: lead.state,
            kind: lead.kind,
            msg: lead.msg.clone(),
            progress: lead.progress,
            title: own.and_then(|record| record.title.clone()),
            app: own
                .and_then(|record| record.app.clone())
                .or_else(|| lead.app.clone()),
            busy_under: self
                .by_id
                .iter()
                .filter(|(id, (record, _))| {
                    !id.is_empty() && matches!(record.state, State::Working | State::Blocked)
                })
                .count(),
            under: under.count(),
        })
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.by_id.len()
    }
}

/// A report that is void as a whole: something in it was over a
/// limit, or was not what it had to be.
struct Void;

/// One report as its sequence gave it, not yet among the records.
struct Report {
    /// The state it names, if it names one Flux knows.
    state: Option<State>,
    /// It said `state=clear`.
    clear: bool,
    /// The record it is for (`""` is the program itself).
    id: String,
    /// The rest of what it said; `state` here is not yet set.
    record: Record,
}

impl Report {
    /// Read a report from the body of its sequence: `key=value`
    /// pairs with `:` between them.
    fn read(body: &str) -> Result<Self, Void> {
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
fn base64(encoded: &str) -> Option<Vec<u8>> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(reports: &[&str]) -> Records {
        let mut records = Records::default();
        for report in reports {
            records.hear(report.as_bytes());
        }
        records
    }

    #[test]
    fn the_question_is_known_and_changes_nothing() {
        let mut records = Records::default();
        assert_eq!(records.hear(b"?"), Heard::Question);
        assert_eq!(records.summary(), None);
        // What Claude Code sends once answered.
        assert_eq!(records.hear(b"state=idle:app=claude-code"), Heard::Report);
        let summary = records.summary().unwrap();
        assert_eq!(summary.state, State::Idle);
        assert_eq!(summary.app.as_deref(), Some("claude-code"));
    }

    #[test]
    fn a_report_replaces_its_record_whole() {
        // "Allow?" and "Flux" in base64.
        let mut records = heard(&["state=blocked:kind=permission:msg=QWxsb3c/:title=Rmx1eA=="]);
        let summary = records.summary().unwrap();
        assert_eq!(summary.state, State::Blocked);
        assert_eq!(summary.kind, Some(Kind::Permission));
        assert_eq!(summary.msg.as_deref(), Some("Allow?"));
        assert_eq!(summary.title.as_deref(), Some("Flux"));

        records.hear(b"state=working:kind=question:progress=40");
        let summary = records.summary().unwrap();
        assert_eq!(summary.state, State::Working);
        assert_eq!(summary.kind, None, "a kind means nothing unless blocked");
        assert_eq!(summary.progress, Some(40));
        assert_eq!(summary.msg, None, "a key not sent is gone");
        assert_eq!(summary.title, None);

        records.hear(b"state=done:progress=40");
        assert_eq!(records.summary().unwrap().progress, None);
    }

    #[test]
    fn spaces_bad_pairs_and_unknown_keys_are_passed_over() {
        let records = heard(&[" state = working : nonsense : KEY=1 : later=x : progress=abc "]);
        let summary = records.summary().unwrap();
        assert_eq!(summary.state, State::Working);
        assert_eq!(summary.progress, None);
        // The last of a repeated key wins.
        let records = heard(&["state=idle:state=blocked:kind=nope"]);
        assert_eq!(records.summary().unwrap().state, State::Blocked);
        assert_eq!(records.summary().unwrap().kind, None);
    }

    #[test]
    fn what_cannot_be_used_changes_nothing() {
        let mut records = heard(&["state=working"]);
        for bad in [
            "",
            "kind=question",
            "state=thinking",
            "state=done:id=a//b",
            "state=done:id=a b",
            "state=done:title=Q",
            // A newline, and an escape, in the text.
            "state=done:msg=YQpi",
            "state=done:msg=G1szMW0=",
            // Not UTF-8.
            "state=done:msg=//8=",
        ] {
            assert_eq!(records.hear(bad.as_bytes()), Heard::Nothing, "{bad:?}");
        }
        assert_eq!(records.summary().unwrap().state, State::Working);
        assert_eq!(records.len(), 1);

        let long = format!("state=done:msg={}", "QUFB".repeat(700));
        assert_eq!(records.hear(long.as_bytes()), Heard::Nothing);
        let huge = format!("state=done:x={}", "a".repeat(5000));
        assert_eq!(records.hear(huge.as_bytes()), Heard::Nothing);
        let deep = "state=done:id=a/b/c/d/e/f/g/h/i";
        assert_eq!(records.hear(deep.as_bytes()), Heard::Nothing);
    }

    #[test]
    fn text_that_reorders_or_hides_is_disarmed() {
        // "a", a right-to-left override, "b", a zero-width space, "c".
        let records = heard(&["state=blocked:msg=YeKArmLigItj"]);
        assert_eq!(records.summary().unwrap().msg.as_deref(), Some("abc"));
    }

    #[test]
    fn the_most_pressing_record_speaks_for_the_pane() {
        let mut records = heard(&[
            "state=working:app=claude-code:title=Rmx1eA==",
            "state=working:id=agents/1",
            "state=done:id=agents/2",
            "state=blocked:id=agents/3:kind=question",
        ]);
        let summary = records.summary().unwrap();
        assert_eq!(summary.state, State::Blocked);
        assert_eq!(summary.kind, Some(Kind::Question));
        assert_eq!(summary.title.as_deref(), Some("Flux"), "the program's own");
        assert_eq!(summary.app.as_deref(), Some("claude-code"));
        assert_eq!((summary.busy_under, summary.under), (2, 3));

        // Clearing a record takes what is under it too.
        assert_eq!(records.hear(b"state=clear:id=agents"), Heard::Report);
        let summary = records.summary().unwrap();
        assert_eq!((summary.state, summary.under), (State::Working, 0));
        assert_eq!(records.hear(b"state=clear:id=agents"), Heard::Nothing);
        assert_eq!(records.hear(b"state=clear"), Heard::Report);
        assert_eq!(records.summary(), None);
    }

    #[test]
    fn ties_go_to_the_programs_own_record_and_clear_is_exact() {
        // All working: the summary's words are the program's own.
        let mut records = heard(&[
            "state=working:id=ab:progress=10",
            "state=working:progress=70",
            "state=working:id=a:progress=20",
        ]);
        assert_eq!(records.summary().unwrap().progress, Some(70));
        // `a` is not `ab`.
        records.hear(b"state=clear:id=a");
        assert_eq!(records.len(), 2);
        assert!(records.by_id.contains_key("ab"));
    }

    #[test]
    fn limits_are_on_the_encoded_text_and_on_keys() {
        assert_eq!(
            Records::default().hear(b"state=done:title=Rmx1eA=="),
            Heard::Report
        );
        // 260 encoded bytes, 195 decoded: over both of a title's limits.
        let long = format!("state=done:title={}", "QUFB".repeat(65));
        assert_eq!(Records::default().hear(long.as_bytes()), Heard::Nothing);
        // 260 encoded bytes that decode to 4: over the encoded one only.
        let padded = format!("state=done:title=Rmx1eA{}", "=".repeat(254));
        assert_eq!(Records::default().hear(padded.as_bytes()), Heard::Nothing);
        let key = "state=done:abcdefghijklmnopq=1";
        assert_eq!(Records::default().hear(key.as_bytes()), Heard::Nothing);
    }

    #[test]
    fn a_label_of_nothing_that_shows_is_no_label() {
        // A Hangul filler and a braille blank.
        let records = heard(&["state=working:title=44Wk4qCA"]);
        assert_eq!(records.summary().unwrap().title, None);
        // A line separator voids the report.
        let mut records = Records::default();
        assert_eq!(records.hear(b"state=working:msg=YeKAqGI="), Heard::Nothing);
        // A word joiner (U+2060) and an isolate (U+2067) are dropped.
        let records = heard(&["state=working:msg=YeKBoGLigadj"]);
        assert_eq!(records.summary().unwrap().msg.as_deref(), Some("abc"));
    }

    #[test]
    fn records_are_capped_and_the_stalest_goes() {
        let mut records = Records::default();
        for n in 0..MOST_RECORDS + 10 {
            records.hear(format!("state=working:id=r{n}").as_bytes());
        }
        assert_eq!(records.len(), MOST_RECORDS);
        assert!(!records.by_id.contains_key("r0"));
        assert!(
            records
                .by_id
                .contains_key(&format!("r{}", MOST_RECORDS + 9))
        );
        assert!(records.forget());
        assert!(!records.forget());
    }

    #[test]
    fn base64_reads_with_and_without_padding() {
        assert_eq!(base64("Rmx1eA==").unwrap(), b"Flux");
        assert_eq!(base64("Rmx1eA").unwrap(), b"Flux");
        assert_eq!(base64("").unwrap(), b"");
        assert_eq!(base64("QQ==").unwrap(), b"A");
        assert!(base64("Q").is_none());
        assert!(base64("Rmx1eA===").is_none());
        assert!(base64("Rm x1").is_none());
    }
}
