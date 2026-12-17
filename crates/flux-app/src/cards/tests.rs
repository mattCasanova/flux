//! Tests of the changes column's model. All pure: diffs and lists are
//! made here, and no git, file, clock or clipboard is touched.

mod rows;
mod words;

use flux_changes::diff::{Body, FileChange, FileDiff, Hunk, Kind, Line, Part, Span};

/// A line of `kind` with its numbers, and `text`.
fn line(kind: Kind, old: Option<usize>, new: Option<usize>, text: &str) -> Line {
    Line {
        kind,
        old,
        new,
        text: text.to_owned(),
        lossy: false,
        crlf: false,
        no_newline: false,
        cut: false,
    }
}

/// A hunk at `old` and `new` (start, count) whose lines are numbered
/// from there: the context lines first, then the removed, then the
/// added, as many as the counts leave.
fn hunk(old: (usize, usize), new: (usize, usize)) -> Hunk {
    let context = old.1.min(new.1);
    let mut lines = Vec::new();
    for at in 0..context {
        lines.push(line(
            Kind::Context,
            Some(old.0 + at),
            Some(new.0 + at),
            "same",
        ));
    }
    for at in context..old.1 {
        lines.push(line(Kind::Removed, Some(old.0 + at), None, "gone"));
    }
    for at in context..new.1 {
        lines.push(line(Kind::Added, None, Some(new.0 + at), "new"));
    }
    Hunk {
        old: Span {
            start: old.0,
            count: old.1,
        },
        new: Span {
            start: new.0,
            count: new.1,
        },
        function: String::new(),
        lines,
        cut: false,
    }
}

/// A part with `body`, changed in place.
const fn part(body: Body) -> Part {
    Part {
        file: FileChange::Changed,
        mode: None,
        similarity: None,
        body,
    }
}

/// A diff of `parts`, its counts from their lines.
fn diff(parts: Vec<Part>) -> FileDiff {
    let lines = || {
        parts
            .iter()
            .filter_map(|part| match &part.body {
                Body::Hunks(hunks) => Some(hunks),
                Body::Nothing | Body::Binary => None,
            })
            .flatten()
            .flat_map(|hunk| &hunk.lines)
    };
    let added = lines().filter(|l| l.kind == Kind::Added).count();
    let removed = lines().filter(|l| l.kind == Kind::Removed).count();
    FileDiff {
        parts,
        added,
        removed,
        left_out: 0,
        cut: false,
    }
}

/// A diff of one part of `hunks`.
fn hunks_diff(hunks: Vec<Hunk>) -> FileDiff {
    diff(vec![part(Body::Hunks(hunks))])
}
