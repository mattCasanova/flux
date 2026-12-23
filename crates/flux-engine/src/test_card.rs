use std::path::{Path, PathBuf};

use flux_cells::{Cell, Row};
use flux_math::{GridSize, TerminalSize};
use flux_paneframe::{Latest, Modes, PaneFrame};

use crate::constants::{CARD_BETWEEN_TENS, CARD_NO_FOLDER, CARD_TENTH};
use crate::shell::{EngineShell, MakeShell, NoShell, ShellStart};

// A stand-in for a shell: no program runs, and its screen is a card
// that shows its own size. A ruler runs along the first row with a
// figure at every tenth column, each row below has its number at
// its left, and in the middle are the size the shell was last told
// and the folder it was to start in.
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
        }
    }

    // No program is there to read it.
    fn send(&mut self, _bytes: Vec<u8>) {}
}

fn card(size: GridSize, folder: Option<&Path>) -> PaneFrame {
    let mut rows: Vec<Vec<char>> = (0..size.rows)
        .map(|row| numbered(row, size.columns))
        .collect();
    // Under the ruler, where there is a row under it.
    let middle = usize::from(size.rows / 2).max(1);
    let folder = folder.map_or_else(
        || CARD_NO_FOLDER.to_owned(),
        |folder| folder.display().to_string(),
    );
    let lines = [format!("{} x {}", size.columns, size.rows), folder];
    for (row, line) in rows.iter_mut().skip(middle).zip(&lines) {
        write_in_the_middle(row, line);
    }
    let rows = rows
        .into_iter()
        .map(|row| Row::new(row.into_iter().map(Cell::new).collect()))
        .collect();
    PaneFrame::new(size, rows)
}

// The ruler on the first row; its own number at the left of each
// row under it.
fn numbered(row: u16, columns: u16) -> Vec<char> {
    if row == 0 {
        return ruler(columns);
    }
    let mut cells = vec![Cell::BLANK.character(); usize::from(columns)];
    write(&mut cells, 0, &row.to_string());
    cells
}

// At each tenth column, which ten it is.
fn ruler(columns: u16) -> Vec<char> {
    (0..=columns / CARD_TENTH)
        .flat_map(|ten| {
            format!("{}{CARD_BETWEEN_TENS}", ten % CARD_TENTH)
                .chars()
                .collect::<Vec<char>>()
        })
        .take(usize::from(columns))
        .collect()
}

fn write_in_the_middle(row: &mut [char], line: &str) {
    let from = row.len().saturating_sub(line.chars().count()) / 2;
    write(row, from, line);
}

// As much of `line` as the row has room for from `from`.
fn write(row: &mut [char], from: usize, line: &str) {
    for (cell, character) in row.iter_mut().skip(from).zip(line.chars()) {
        *cell = character;
    }
}
