//! The links in a snapshot: those the program marked, and the URLs
//! read out of the text, across rows that wrap.

use flux_types::{CellFlags, TerminalGrid};

/// Underline every cell of the grid's links.
pub(super) fn underline_links(grid: &mut TerminalGrid) {
    let cols = grid.cols;
    for link in &grid.links {
        for &(row, col) in &link.cells {
            // A link's cells are cells of this grid: they were read
            // off it.
            if let Some(cell) = grid.cells.get_mut(row * cols + col) {
                cell.flags |= CellFlags::UNDERLINE;
            }
        }
    }
}

/// The links in a screen of text: `text` is each row's characters
/// with the column each stands in, `runs_on` says which rows wrap
/// into the next, and `marked` are the cells a program made a link
/// itself.
///
/// A program's own links come first and as they are. Then URLs found
/// in the text, a wrapped line read as one; a URL on cells already
/// marked is left to the mark. A URL that runs off the bottom of the
/// screen (its line wraps on below the last row) is not a link: what
/// shows is not all of it, and it must not open as if it were.
pub(super) fn links_in(
    text: &[Vec<(char, usize)>],
    runs_on: &[bool],
    marked: Vec<((usize, usize), String)>,
) -> Vec<flux_types::GridLink> {
    let mut links = marked_links(marked);
    let taken: std::collections::HashSet<(usize, usize)> = links
        .iter()
        .flat_map(|link| link.cells.iter().copied())
        .collect();

    let rows = runs_on.len();
    // A row past the last does not run on.
    let wraps = |row: usize| runs_on.get(row).is_some_and(|runs_on| *runs_on);
    let mut first = 0;
    while first < rows {
        let mut last = first;
        while last + 1 < rows && wraps(last) {
            last += 1;
        }
        let rows_of_line = || text.iter().enumerate().skip(first).take(last + 1 - first);
        let line = WrappedLine {
            cells: rows_of_line()
                .flat_map(|(row, chars)| chars.iter().map(move |(_, col)| (row, *col)))
                .collect(),
            chars: rows_of_line()
                .flat_map(|(_, chars)| chars.iter().map(|(c, _)| *c))
                .collect(),
            cut_off: wraps(last),
        };
        line.push_urls(&taken, &mut links);
        first = last + 1;
    }
    links
}

/// The links a program marked itself (OSC 8), from their cells in
/// reading order: neighbors with one target are one link.
fn marked_links(marked: Vec<((usize, usize), String)>) -> Vec<flux_types::GridLink> {
    let mut links: Vec<flux_types::GridLink> = Vec::new();
    for (cell, target) in marked {
        match links.last_mut() {
            Some(last)
                if last.target == target
                    && last.cells.last().is_some_and(|&(row, col)| {
                        (row, col + 1) == cell || (row + 1 == cell.0 && cell.1 == 0)
                    }) =>
            {
                last.cells.push(cell);
            }
            _ => links.push(flux_types::GridLink {
                cells: vec![cell],
                target,
            }),
        }
    }
    links
}

/// One line of text as it was written, however many rows it wraps
/// over. `cells` and `chars` are one list read two ways: where each
/// character stands, and what it is.
struct WrappedLine {
    cells: Vec<(usize, usize)>,
    chars: Vec<char>,
    /// The line goes on below the screen.
    cut_off: bool,
}

impl WrappedLine {
    /// Add a link for each URL in the line, but for one on cells
    /// already `taken` and one that runs off the screen.
    fn push_urls(
        &self,
        taken: &std::collections::HashSet<(usize, usize)>,
        links: &mut Vec<flux_types::GridLink>,
    ) {
        // Cheap for the usual line, which has no colon in it.
        if !self.chars.contains(&':') {
            return;
        }
        for (start, end) in crate::links::urls(&self.chars) {
            // A URL found in `chars` lies within it.
            let (Some(url_cells), Some(url)) =
                (self.cells.get(start..end), self.chars.get(start..end))
            else {
                log::error!(
                    "a URL was found at characters {start}..{end} of a line of {} ({} cells); it is not made a link",
                    self.chars.len(),
                    self.cells.len()
                );
                continue;
            };
            let runs_off = self.cut_off && end == self.chars.len();
            if runs_off || url_cells.iter().any(|cell| taken.contains(cell)) {
                continue;
            }
            links.push(flux_types::GridLink {
                cells: url_cells.to_vec(),
                target: url.iter().collect(),
            });
        }
    }
}
