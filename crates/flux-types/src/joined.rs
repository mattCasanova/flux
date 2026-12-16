//! Cells that hold more than one code point: a letter and the accent
//! that combines with it, a sign and the selector that makes it an
//! emoji. A cell has room for one character; the others are kept by
//! the grid, for the few cells that have any.

use crate::{CellFlags, TerminalGrid};

impl TerminalGrid {
    /// Say that the cell at (`row`, `col`) is followed by the code
    /// points of `more`, drawn with it as one thing. The cell is
    /// flagged [`CellFlags::JOINED`]. Nothing is done for a place
    /// outside the grid (`get` says so in the log) or for no code
    /// points.
    pub fn join(&mut self, row: usize, col: usize, more: &[char]) {
        if more.is_empty() || row >= self.rows || col >= self.cols {
            return;
        }
        let mut cell = *self.get(row, col);
        let text: String = std::iter::once(cell.character)
            .chain(more.iter().copied())
            .collect();
        cell.flags |= CellFlags::JOINED;
        self.set(row, col, cell);
        self.joined.insert((row, col), text);
    }

    /// All the code points of the cell at (`row`, `col`) as one
    /// text, when it has more than its own character. None for any
    /// other cell, and for a cell that was written over since it was
    /// joined: a new cell does not carry the flag.
    #[must_use]
    pub fn joined_at(&self, row: usize, col: usize) -> Option<&str> {
        if row >= self.rows || col >= self.cols {
            return None;
        }
        // The flag first: this is asked of every cell of every
        // frame, and nearly none has it.
        let cell = self.get(row, col);
        if !cell.flags.contains(CellFlags::JOINED) {
            return None;
        }
        let text = self.joined.get(&(row, col))?;
        text.starts_with(cell.character).then_some(text.as_str())
    }
}

#[cfg(test)]
mod tests {
    use crate::{CellData, CellFlags, TerminalGrid};

    fn cell(character: char) -> CellData {
        CellData {
            character,
            ..CellData::default()
        }
    }

    /// A joined cell gives its character and what follows as one
    /// text and is flagged; its neighbors and a place off the grid
    /// give nothing.
    #[test]
    fn a_joined_cell_gives_all_its_code_points() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.set(1, 2, cell('e'));
        grid.join(1, 2, &['\u{301}', '\u{308}']);
        assert_eq!(grid.joined_at(1, 2), Some("e\u{301}\u{308}"));
        assert!(grid.get(1, 2).flags.contains(CellFlags::JOINED));
        assert_eq!(grid.get(1, 2).character, 'e');
        for (row, col) in [(1, 1), (1, 3), (0, 2), (2, 2), (1, 4), (9, 9)] {
            assert_eq!(grid.joined_at(row, col), None, "({row}, {col})");
        }
    }

    /// Nothing is joined by no code points or at a place off the
    /// grid, and a cell written over since is no longer joined, even
    /// by a cell with the same character or the same flag.
    #[test]
    fn a_cell_written_over_is_not_joined() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.set(0, 0, cell('e'));
        grid.join(0, 0, &[]);
        assert_eq!(grid.joined_at(0, 0), None);
        assert!(!grid.get(0, 0).flags.contains(CellFlags::JOINED));
        // Off the grid one way or the other: nothing is joined and
        // no cell is read or written, which the log would say.
        let ((), log) = flux_testlog::logged(|| {
            for (row, col) in [(0, 4), (2, 0), (2, 4)] {
                grid.join(row, col, &['\u{301}']);
                assert_eq!(grid.joined_at(row, col), None, "({row}, {col})");
            }
        });
        assert_eq!(log, Vec::new(), "no cell off the grid was touched");

        grid.join(0, 0, &['\u{301}']);
        assert_eq!(grid.joined_at(0, 0), Some("e\u{301}"));
        grid.set(0, 0, cell('e'));
        assert_eq!(
            grid.joined_at(0, 0),
            None,
            "written over with the same letter"
        );
        let flagged = CellData {
            flags: CellFlags::JOINED,
            ..cell('x')
        };
        grid.set(0, 0, flagged);
        assert_eq!(grid.joined_at(0, 0), None, "another letter with the flag");
    }
}
