//! git's output cut into records, and what is said of a record that
//! cannot be read.

use std::fmt;

/// How git's output ended: whole, or cut where Flux stopped reading
/// it (the app reads so much and no more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// All of it was read.
    Whole,
    /// It was cut: what came after was not read.
    Cut,
}

/// Output of git's that Flux could not read. It is shown whole, as
/// its `Display` writes it; only `why` is read alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// What was being read: `git status`, a diff, a count of lines.
    pub(crate) what: &'static str,
    /// Which record (or line) it was, from 1.
    pub(crate) at: usize,
    /// The record as text, cut short ([`SHOWN`] characters at most).
    pub(crate) record: String,
    /// What was wrong with it.
    pub why: &'static str,
}

/// How much of a record an error shows.
const SHOWN: usize = 120;

impl Unread {
    /// Record `at` of what was read as `what`, which is wrong for the
    /// reason `why`. The record is kept as text, cut short.
    #[must_use]
    pub fn new(what: &'static str, at: usize, record: &[u8], why: &'static str) -> Self {
        let record = String::from_utf8_lossy(record)
            .chars()
            .take(SHOWN)
            .collect();
        Self {
            what,
            at,
            record,
            why,
        }
    }
}

impl fmt::Display for Unread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} could not be read: {} (record {}: {:?})",
            self.what, self.why, self.at, self.record
        )
    }
}

/// The records of `bytes`, each of which ends with `end_of_record`.
///
/// The end is a NUL for output written with `-z`, a newline for a
/// diff, and that byte is left off. Of output that was cut, the last
/// record, which has lost its end, is left out.
///
/// # Errors
///
/// Of whole output, a last record with no end, named by `what`.
pub(crate) fn split<'a>(
    bytes: &'a [u8],
    end_of_record: u8,
    end: End,
    what: &'static str,
) -> Result<Vec<&'a [u8]>, Unread> {
    let ended = |b: &u8| *b == end_of_record;
    // Where the record after the last end starts.
    let after_last_end = match bytes.iter().rposition(ended) {
        Some(at) => at + 1,
        None => 0,
    };
    let (whole, rest) = bytes.split_at(after_last_end);
    if !rest.is_empty() && end == End::Whole {
        let at = whole.iter().filter(|&b| ended(b)).count() + 1;
        return Err(Unread::new(
            what,
            at,
            rest,
            "the output ends inside a record",
        ));
    }
    match whole.strip_suffix(&[end_of_record]) {
        Some(body) => Ok(body.split(ended).collect()),
        None => Ok(Vec::new()),
    }
}

/// A number written in decimal digits, nothing else.
///
/// # Errors
///
/// Anything but decimal digits, or a number too large to hold.
pub(crate) fn number(digits: &[u8]) -> Result<usize, &'static str> {
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err("a number that is not decimal digits");
    }
    digits
        .iter()
        .try_fold(0_usize, |sum, digit| {
            sum.checked_mul(10)?.checked_add(usize::from(digit - b'0'))
        })
        .ok_or("a number too large to hold")
}
