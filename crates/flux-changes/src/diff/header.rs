//! The lines of a diff that are not lines of the file: a part's
//! header, and a hunk's `@@` line.

use super::{Body, FileChange, LINE_BYTES, Mode, Part, Span};
use crate::records;

/// A part as `diff --git` opens it, before its header says more.
pub(super) const fn opened() -> Part {
    Part {
        file: FileChange::Changed,
        mode: None,
        similarity: None,
        body: Body::Nothing,
    }
}

/// Take one header line into `part`. `old_mode` holds an `old mode`
/// line until the `new mode` after it. The paths on the `index`,
/// `---`, `+++` and `rename` lines are read past: the caller knows
/// which file it asked for.
pub(super) fn read(
    part: &mut Part,
    old_mode: &mut Option<Mode>,
    line: &[u8],
) -> Result<(), &'static str> {
    if let Some(mode) = line.strip_prefix(b"old mode ") {
        *old_mode = Some(mode_of(mode)?);
    } else if let Some(mode) = line.strip_prefix(b"new mode ") {
        let old = old_mode
            .take()
            .ok_or("`new mode` with no `old mode` before it")?;
        part.mode = Some((old, mode_of(mode)?));
    } else if let Some(mode) = line.strip_prefix(b"new file mode ") {
        part.file = FileChange::Added(mode_of(mode)?);
    } else if let Some(mode) = line.strip_prefix(b"deleted file mode ") {
        part.file = FileChange::Deleted(mode_of(mode)?);
    } else if let Some(percent) = line.strip_prefix(b"similarity index ") {
        part.similarity = Some(percent_of(percent)?);
    } else if line.starts_with(b"rename from ") || line.starts_with(b"rename to ") {
        part.file = FileChange::Renamed;
    } else if line.starts_with(b"copy from ") || line.starts_with(b"copy to ") {
        part.file = FileChange::Copied;
    } else if line.starts_with(b"Binary files ") && line.ends_with(b" differ") {
        part.body = Body::Binary;
    } else if !read_past(line) {
        return Err("a header line git does not write");
    }
    Ok(())
}

/// Header lines that say nothing the caller needs.
fn read_past(line: &[u8]) -> bool {
    ["index ", "--- ", "+++ ", "dissimilarity index "]
        .iter()
        .any(|start| line.starts_with(start.as_bytes()))
}

/// Octal digits.
fn mode_of(digits: &[u8]) -> Result<Mode, &'static str> {
    if digits.is_empty() || !digits.iter().all(|b| (b'0'..=b'7').contains(b)) {
        return Err("a mode that is not octal digits");
    }
    digits
        .iter()
        .try_fold(0_u32, |mode, digit| {
            mode.checked_mul(8)?.checked_add(u32::from(digit - b'0'))
        })
        .map(Mode)
        .ok_or("a mode too large to hold")
}

/// `90%`.
fn percent_of(text: &[u8]) -> Result<usize, &'static str> {
    let digits = text.strip_suffix(b"%").ok_or("a similarity with no `%`")?;
    match records::number(digits)? {
        percent @ 0..=100 => Ok(percent),
        _ => Err("a similarity over 100%"),
    }
}

/// `@@ -start,count +start,count @@ function`. A count left out is
/// 1.
pub(super) fn hunk(line: &[u8]) -> Result<(Span, Span, String), &'static str> {
    let rest = line
        .strip_prefix(b"@@ -")
        .ok_or("a hunk header that does not start `@@ -`")?;
    let close = rest
        .windows(3)
        .position(|three| three == b" @@")
        .ok_or("a hunk header with no closing `@@`")?;
    let (ranges, after) = rest.split_at(close);
    let function = match after.strip_prefix(b" @@") {
        Some([]) => &[][..],
        Some([b' ', text @ ..]) => text,
        Some(_) | None => return Err("text right after the closing `@@`"),
    };
    if function.len() > LINE_BYTES {
        return Err("a function's text longer than git writes");
    }
    let ranges: Vec<&[u8]> = ranges.split(|b| *b == b' ').collect();
    let [old, new] = ranges.as_slice() else {
        return Err("a hunk header without two ranges");
    };
    let new = new
        .strip_prefix(b"+")
        .ok_or("a hunk header whose second range has no `+`")?;
    Ok((
        span(old)?,
        span(new)?,
        String::from_utf8_lossy(function).into_owned(),
    ))
}

/// `start,count` or `start`.
fn span(range: &[u8]) -> Result<Span, &'static str> {
    let halves: Vec<&[u8]> = range.split(|b| *b == b',').collect();
    match halves.as_slice() {
        [start] => Ok(Span {
            start: records::number(start)?,
            count: 1,
        }),
        [start, count] => Ok(Span {
            start: records::number(start)?,
            count: records::number(count)?,
        }),
        _ => Err("a range that is not `start,count`"),
    }
}
