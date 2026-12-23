use std::error::Error;

use flux_cells::Row;
use flux_math::GridSize;
use flux_paneframe::PaneFrame;

// Why a pane has no shell, as what the pane shows in the shell's
// place: the error and each cause after it, a line each.
#[derive(Debug)]
pub(crate) struct Reason {
    lines: Vec<String>,
}

impl Reason {
    pub(crate) fn of(error: &(dyn Error + 'static)) -> Self {
        let mut lines = Vec::new();
        let mut link = Some(error);
        while let Some(said) = link {
            lines.push(readable(&said.to_string()));
            link = said.source();
        }
        Self { lines }
    }

    // A line longer than the pane is wide goes on to the next row:
    // the last cause is the system's own word, the one worth
    // reading, and is not to be cut off at the pane's edge.
    pub(crate) fn frame(&self, size: GridSize) -> PaneFrame {
        let across = usize::from(size.columns).max(1);
        let rows = self
            .lines
            .iter()
            .flat_map(|line| {
                let characters: Vec<char> = line.chars().collect();
                characters
                    .chunks(across)
                    .map(|row| Row::from(row.iter().collect::<String>().as_str()))
                    .collect::<Vec<Row>>()
            })
            .collect();
        PaneFrame::new(size, rows)
    }
}

// A cell holds one character that draws: an error's words may hold
// a line break or a tab, which is none.
fn readable(words: &str) -> String {
    words
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::io;

    use flux_cells::Row;
    use flux_math::GridSize;

    use super::Reason;
    use crate::shell::NoShell;

    fn rows(reason: &Reason, columns: u16) -> Vec<Row> {
        reason.frame(GridSize { columns, rows: 10 }).rows().to_vec()
    }

    #[test]
    fn a_reason_is_the_error_and_each_cause_after_it_a_line_each() {
        let error = NoShell::new(io::Error::other("no PTY is left"));
        let reason = Reason::of(&error);
        assert_eq!(
            rows(&reason, 40),
            ["no shell could be started", "no PTY is left"].map(Row::from)
        );
    }

    #[test]
    fn a_line_longer_than_the_pane_is_wide_goes_on_to_the_next_row() {
        let reason = Reason::of(&NoShell::new("ten chars."));
        assert_eq!(
            rows(&reason, 8),
            ["no shell", " could b", "e starte", "d", "ten char", "s."].map(Row::from)
        );
        assert_eq!(rows(&reason, 0).len(), 35, "a column at least");
    }

    #[test]
    fn a_line_break_or_a_tab_in_an_errors_words_is_a_space() {
        let reason = Reason::of(&NoShell::new("one\ntwo\tthree"));
        assert_eq!(rows(&reason, 40)[1], Row::from("one two three"));
    }
}
