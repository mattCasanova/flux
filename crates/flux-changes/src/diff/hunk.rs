//! Reading a diff line by line: which part and hunk a line belongs
//! to, its numbers in each file, and which lines are kept.

use super::{Body, FileDiff, Hunk, Kind, Line, MOST_LINES, Mode, header};
use crate::records::End;

/// The line git writes after one that ends its file with no newline
/// (always in English: the app runs git with `LC_ALL=C`).
const NO_NEWLINE: &[u8] = b"\\ No newline at end of file";

/// The most bytes of one line kept: a minified file can be one line
/// of megabytes.
const LINE_BYTES: usize = 4_096;

/// Where the reading is, and what it has made so far.
#[derive(Default)]
pub(super) struct Reader {
    diff: FileDiff,
    /// An `old mode` line waiting for its `new mode`.
    old_mode: Option<Mode>,
    /// The hunk last opened, from its `@@` line to the next part.
    hunk: Option<Place>,
    /// Lines kept so far, in every hunk.
    kept: usize,
}

/// How far into a hunk the reading is.
struct Place {
    /// Lines still to come in the old file and in the new.
    old_left: usize,
    new_left: usize,
    /// The numbers the next line in each file will have.
    old_next: usize,
    new_next: usize,
    /// Whether the hunk was opened before [`MOST_LINES`] were kept.
    kept: bool,
    /// Whether the last line read was kept, once one has been read.
    last: Option<bool>,
}

impl Place {
    const fn open(&self) -> bool {
        self.old_left > 0 || self.new_left > 0
    }

    /// Count one line of `kind` off the hunk: its numbers in the old
    /// file and the new.
    fn step(&mut self, kind: Kind) -> Result<(Option<usize>, Option<usize>), &'static str> {
        let (in_old, in_new) = match kind {
            Kind::Context => (true, true),
            Kind::Removed => (true, false),
            Kind::Added => (false, true),
        };
        let old = in_old
            .then(|| take(&mut self.old_left, &mut self.old_next))
            .transpose()?;
        let new = in_new
            .then(|| take(&mut self.new_left, &mut self.new_next))
            .transpose()?;
        Ok((old, new))
    }
}

/// One line off a side of a hunk: its number.
fn take(left: &mut usize, next: &mut usize) -> Result<usize, &'static str> {
    *left = left
        .checked_sub(1)
        .ok_or("more lines than the hunk's header says")?;
    let number = *next;
    *next = next
        .checked_add(1)
        .ok_or("a line number too large to hold")?;
    Ok(number)
}

impl Reader {
    /// Take in one line, its newline gone.
    pub(super) fn read(&mut self, line: &[u8]) -> Result<(), &'static str> {
        if self.hunk.as_ref().is_some_and(Place::open) {
            return self.line(line);
        }
        if line.starts_with(b"diff --git ") {
            self.no_mode_waiting()?;
            self.hunk = None;
            self.diff.parts.push(header::opened());
            Ok(())
        } else if line.starts_with(b"@@ ") {
            self.open_hunk(line)
        } else if line.starts_with(b"\\") {
            self.mark(line)
        } else if self.hunk.is_none() {
            let part = self
                .diff
                .parts
                .last_mut()
                .ok_or("a line before any `diff --git`")?;
            header::read(part, &mut self.old_mode, line)
        } else {
            Err("a line after a hunk that opens no hunk and no part")
        }
    }

    /// The diff, once every line is read.
    pub(super) fn finish(mut self, end: End) -> Result<FileDiff, &'static str> {
        match end {
            End::Cut => {
                self.cut_inside_hunk()?;
                self.diff.cut = true;
                Ok(self.diff)
            }
            End::Whole => {
                if self.hunk.as_ref().is_some_and(Place::open) {
                    return Err("the diff ends inside a hunk");
                }
                self.no_mode_waiting()?;
                Ok(self.diff)
            }
        }
    }

    /// git's output was cut: a hunk still open is cut, and the lines
    /// still to come in it are left out. Each takes a line off one
    /// side at least, so there are as many as the larger side's.
    fn cut_inside_hunk(&mut self) -> Result<(), &'static str> {
        let Some(place) = self.hunk.as_ref().filter(|place| place.open()) else {
            return Ok(());
        };
        self.diff.left_out = self
            .diff
            .left_out
            .checked_add(place.old_left.max(place.new_left))
            .ok_or("more lines left out than can be counted")?;
        if place.kept {
            cut_last_hunk(&mut self.diff)?;
        }
        Ok(())
    }

    const fn no_mode_waiting(&self) -> Result<(), &'static str> {
        match self.old_mode {
            Some(_) => Err("`old mode` with no `new mode` after it"),
            None => Ok(()),
        }
    }

    fn open_hunk(&mut self, line: &[u8]) -> Result<(), &'static str> {
        self.no_mode_waiting()?;
        let (old, new, function) = header::hunk(line)?;
        let kept = self.kept < MOST_LINES;
        let part = self
            .diff
            .parts
            .last_mut()
            .ok_or("a hunk before any `diff --git`")?;
        let hunk = kept.then(|| Hunk {
            old,
            new,
            function,
            lines: Vec::new(),
            cut: false,
        });
        match &mut part.body {
            Body::Hunks(hunks) => hunks.extend(hunk),
            body @ Body::Nothing => *body = Body::Hunks(hunk.into_iter().collect()),
            Body::Binary => return Err("a hunk in a binary file"),
        }
        self.hunk = Some(Place {
            old_left: old.count,
            new_left: new.count,
            old_next: old.start,
            new_next: new.start,
            kept,
            last: None,
        });
        Ok(())
    }

    /// A line of the hunk being read.
    fn line(&mut self, line: &[u8]) -> Result<(), &'static str> {
        let (kind, bytes) = match line.split_first() {
            Some((b' ', bytes)) => (Kind::Context, bytes),
            Some((b'-', bytes)) => (Kind::Removed, bytes),
            Some((b'+', bytes)) => (Kind::Added, bytes),
            Some((b'\\', _)) => return self.mark(line),
            // `diff.suppressBlankEmpty` leaves out the space before
            // an empty line around the change.
            None => (Kind::Context, &[][..]),
            Some(_) => return Err("a line in a hunk that starts with none of ` `, `-`, `+`"),
        };
        let place = self.hunk.as_mut().ok_or("a line outside a hunk")?;
        let (old, new) = place.step(kind)?;
        match kind {
            Kind::Added => self.diff.added += 1,
            Kind::Removed => self.diff.removed += 1,
            Kind::Context => {}
        }
        if !place.kept || self.kept >= MOST_LINES {
            self.diff.left_out += 1;
            place.last = Some(false);
            if place.kept {
                // Opened in time, but the most lines came first.
                cut_last_hunk(&mut self.diff)?;
            }
            return Ok(());
        }
        let hunk = last_hunk(&mut self.diff).ok_or("a kept hunk that is not there")?;
        hunk.lines.push(made(kind, old, new, bytes));
        self.kept += 1;
        place.last = Some(true);
        Ok(())
    }

    /// `\ No newline at end of file`: the line before it ends the
    /// file it is in with no newline. Any other line that starts with
    /// `\` is not git's.
    fn mark(&mut self, line: &[u8]) -> Result<(), &'static str> {
        if line != NO_NEWLINE {
            return Err("a `\\` line that is not `\\ No newline at end of file`");
        }
        let place = self.hunk.as_ref().ok_or("`\\` outside a hunk")?;
        match place.last {
            None => Err("`\\` before any line of its hunk"),
            // The line was left out, and its mark with it.
            Some(false) => Ok(()),
            Some(true) => {
                let line = last_hunk(&mut self.diff)
                    .and_then(|hunk| hunk.lines.last_mut())
                    .ok_or("a kept line that is not there")?;
                line.no_newline = true;
                Ok(())
            }
        }
    }
}

fn cut_last_hunk(diff: &mut FileDiff) -> Result<(), &'static str> {
    let hunk = last_hunk(diff).ok_or("a kept hunk that is not there")?;
    hunk.cut = true;
    Ok(())
}

fn last_hunk(diff: &mut FileDiff) -> Option<&mut Hunk> {
    match &mut diff.parts.last_mut()?.body {
        Body::Hunks(hunks) => hunks.last_mut(),
        Body::Nothing | Body::Binary => None,
    }
}

/// A line kept: its bytes as text, a carriage return at the end
/// taken off and said, and cut short if it is long.
fn made(kind: Kind, old: Option<usize>, new: Option<usize>, bytes: &[u8]) -> Line {
    let (bytes, crlf) = match bytes.strip_suffix(b"\r") {
        Some(bytes) => (bytes, true),
        None => (bytes, false),
    };
    let (bytes, cut) = shortened(bytes);
    let (text, lossy) = match String::from_utf8(bytes.to_vec()) {
        Ok(text) => (text, false),
        Err(not_text) => (
            String::from_utf8_lossy(not_text.as_bytes()).into_owned(),
            true,
        ),
    };
    Line {
        kind,
        old,
        new,
        text,
        lossy,
        crlf,
        no_newline: false,
        cut,
    }
}

/// At most [`LINE_BYTES`] of `bytes`, with no character cut in two,
/// and whether they were cut.
fn shortened(bytes: &[u8]) -> (&[u8], bool) {
    if bytes.len() <= LINE_BYTES {
        return (bytes, false);
    }
    let kept = bytes.split_at(LINE_BYTES).0;
    (kept.split_at(whole(kept)).0, true)
}

/// How many bytes of `kept` hold whole characters: all of them, but
/// for a character whose end the cut left out.
fn whole(kept: &[u8]) -> usize {
    // The last byte that is not `10xx_xxxx`, which goes on with a
    // character begun before it. A character is four bytes at most,
    // so it starts three back at most.
    let start = (kept.len().saturating_sub(3)..kept.len())
        .rev()
        .find(|at| kept.get(*at).is_some_and(|byte| byte & 0xC0 != 0x80));
    let Some(start) = start else {
        // No character starts there: the bytes are not UTF-8.
        return kept.len();
    };
    // An error with no length: the bytes end inside the character
    // begun at `start`. Any other error is of bytes that are not
    // UTF-8, which are shown, as whole characters are.
    let cut_inside =
        std::str::from_utf8(kept.split_at(start).1).is_err_and(|error| error.error_len().is_none());
    if cut_inside { start } else { kept.len() }
}
