use std::path::{Path, PathBuf};

use flux_cells::{Ansi, Cell as Written, CellColor, Cursor, Row};
use flux_math::{GridSize, RowsUp, TerminalSize};
use flux_paneframe::{
    BlockId, BlockOffers, BlockPart, BlockText, BranchTold, ChangesTold, Facts, Latest, Modes,
    NoClear, PaneFrame, Picking, Selecting,
};
use flux_shell::LineKeys;

use crate::constants::{
    CARD_BETWEEN_TENS, CARD_CUBE, CARD_GRAYS, CARD_MARKS, CARD_NO_FOLDER, CARD_SIXTEEN, CARD_TENTH,
};
use crate::shell::{EngineShell, MakeShell, NoShell, Sent, ShellStart, Signs};

// A stand-in for a shell: no program runs, and its screen is a card
// that shows its own size. A ruler runs along the first row with a
// figure at every tenth column, each row below has its number at
// its left, and in the middle are the size the shell was last told
// and the folder it was to start in. Its cursor is on the last
// figure of that size, so a block shows a character under it.
// Under those, where there are
// rows for them: the sixteen colors as text, the sixteen behind
// blank cells, bold, italic, dim and inverse, each by name, and
// some of the 256 past the sixteen behind blank cells: the cube's
// levels of red, of green and of blue, and the grays.
//
// Flux itself never makes one: it is what the tests and the
// `picture` example fill a pane with, where no shell may be started.
// It is here, public, and not in a crate for tests, as it is the
// engine's two traits it stands in for.
#[derive(Clone, Copy, Debug, Default)]
pub struct TestCards;

impl MakeShell for TestCards {
    fn make(&mut self, start: ShellStart<'_>) -> Result<Box<dyn EngineShell>, NoShell> {
        Ok(Box::new(TestCard {
            folder: start.folder.map(Path::to_path_buf),
            size: start.size.grid,
        }))
    }
}

#[derive(Debug)]
struct TestCard {
    folder: Option<PathBuf>,
    size: GridSize,
}

impl EngineShell for TestCard {
    // A card shows its cells and nothing of a cell's pixels.
    fn resize(&mut self, size: TerminalSize) {
        self.size = size.grid;
    }

    fn show(&mut self, _shown: bool) {}

    fn latest(&mut self) -> Latest {
        Latest {
            frame: Some(card(self.size, self.folder.as_deref())),
            ended: false,
            modes: Modes::default(),
            facts: Facts::NONE,
            replies: Vec::new(),
            started: Vec::new(),
            names: None,
            copies: Vec::new(),
        }
    }

    // It has no prompt.
    fn branch_is(&mut self, _: BranchTold) {}

    fn changes_are(&mut self, _: ChangesTold) {}

    // No program is there to read it, and none to refuse it.
    fn send(&mut self, _bytes: Vec<u8>) -> Sent {
        Sent::Taken
    }

    // A card is at no prompt, and is sent neither.
    fn line_keys(&self) -> LineKeys {
        LineKeys::PLAIN
    }

    // A card is all in view: it keeps nothing to scroll to.
    fn scroll(&mut self, _by: RowsUp) {}

    fn rest(&mut self) {}

    fn select(&mut self, _: Selecting) {}

    fn selected_text(&self) -> Option<String> {
        None
    }

    fn block_offers(&self, _prompt: BlockId) -> Option<BlockOffers> {
        None
    }

    fn block_text(&self, _prompt: BlockId, _part: BlockPart) -> Option<BlockText> {
        None
    }

    fn pick(&mut self, _: Picking) {}

    fn last_ended_block(&self) -> Option<BlockId> {
        None
    }

    fn clear(&mut self) -> Result<(), NoClear> {
        Err(NoClear::NoShell)
    }

    fn signs(&self) -> Signs {
        Signs::default()
    }
}

fn card(size: GridSize, folder: Option<&Path>) -> PaneFrame {
    let mut rows: Vec<Vec<Written>> = (0..size.rows)
        .map(|row| numbered(row, size.columns))
        .collect();
    // Under the ruler, where there is a row under it.
    let middle = usize::from(size.rows / 2).max(1);
    let folder = folder.map_or_else(
        || CARD_NO_FOLDER.to_owned(),
        |folder| folder.display().to_string(),
    );
    let lines = [
        plain(&format!("{} x {}", size.columns, size.rows)),
        plain(&folder),
        sixteen_as_text(),
        sixteen_behind(),
        marks(),
        past_the_sixteen(),
    ];
    let mut ends_of_lines = Vec::new();
    for ((number, row), line) in rows.iter_mut().enumerate().skip(middle).zip(&lines) {
        let from = write_in_the_middle(row, line, number.to_string().len() + 1);
        ends_of_lines.push((from + line.len().saturating_sub(1), number));
    }
    let frame = PaneFrame::new(size, rows.into_iter().map(Row::new).collect());
    // The first line written is the size. A card too small to hold
    // its last figure, or any line at all, has no cursor.
    let cursor = ends_of_lines
        .first()
        .and_then(|&(column, row)| on_the_card(column, row, size));
    match cursor {
        Some(cursor) => frame.with_cursor(cursor),
        None => frame,
    }
}

fn on_the_card(column: usize, row: usize, size: GridSize) -> Option<Cursor> {
    let column = u16::try_from(column).ok().filter(|at| *at < size.columns)?;
    let row = u16::try_from(row).ok().filter(|at| *at < size.rows)?;
    Some(Cursor::at(column, row))
}

fn plain(line: &str) -> Vec<Written> {
    line.chars().map(Written::new).collect()
}

fn sixteen_as_text() -> Vec<Written> {
    CARD_SIXTEEN
        .chars()
        .zip(Ansi::ALL)
        .map(|(figure, color)| Written::new(figure).with_foreground(color.color()))
        .collect()
}

fn sixteen_behind() -> Vec<Written> {
    Ansi::ALL
        .map(|color| Written::BLANK.with_background(color.color()))
        .to_vec()
}

// Each mark's name, written with the mark, a plain blank between
// two of them.
fn marks() -> Vec<Written> {
    let words: Vec<Vec<Written>> = CARD_MARKS
        .iter()
        .map(|(name, mark)| {
            name.chars()
                .map(|letter| Written::new(letter).with(*mark))
                .collect()
        })
        .collect();
    words.join(&Written::BLANK)
}

// A plain blank between the cube's colors and the grays.
fn past_the_sixteen() -> Vec<Written> {
    let behind = |number: u8| Written::BLANK.with_background(CellColor::Indexed(number));
    let cube: Vec<Written> = CARD_CUBE.into_iter().map(behind).collect();
    let grays: Vec<Written> = CARD_GRAYS.map(behind).collect();
    [cube, grays].join(&Written::BLANK)
}

// The ruler on the first row; its own number at the left of each
// row under it.
fn numbered(row: u16, columns: u16) -> Vec<Written> {
    if row == 0 {
        return plain(&ruler(columns));
    }
    let mut cells = vec![Written::BLANK; usize::from(columns)];
    write(&mut cells, 0, &plain(&row.to_string()));
    cells
}

// At each tenth column, which ten it is.
fn ruler(columns: u16) -> String {
    (0..=columns / CARD_TENTH)
        .flat_map(|ten| {
            format!("{}{CARD_BETWEEN_TENS}", ten % CARD_TENTH)
                .chars()
                .collect::<Vec<char>>()
        })
        .take(usize::from(columns))
        .collect()
}

// No further left than `least`, so that a narrow card's rows keep
// their numbers: a line of blank cells would else leave a row with
// nothing written on it. It says the column the line starts in.
fn write_in_the_middle(row: &mut [Written], line: &[Written], least: usize) -> usize {
    let from = (row.len().saturating_sub(line.len()) / 2).max(least);
    write(row, from, line);
    from
}

// As much of `line` as the row has room for from `from`.
fn write(row: &mut [Written], from: usize, line: &[Written]) {
    for (cell, written) in row.iter_mut().skip(from).zip(line) {
        *cell = *written;
    }
}
