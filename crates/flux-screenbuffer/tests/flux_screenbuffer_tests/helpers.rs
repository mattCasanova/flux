use flux_cells::{Cell, Lifted, Row};
use flux_math::GridSize;
use flux_screenbuffer::{Happened, OscEnd, Screen, ScreenBuffer, Title};

pub(crate) fn screen(columns: u16, rows: u16) -> ScreenBuffer {
    ScreenBuffer::new(GridSize { columns, rows })
}

// What a lift gave, each as the row of cells it is. One given as
// its text is that row whole, a cell for each character in the look
// its run has, and its line goes on.
pub(crate) fn as_rows(lifted: Vec<Lifted>) -> Vec<Row> {
    lifted
        .into_iter()
        .map(|one| match one {
            Lifted::Row(row) => row,
            Lifted::Text(row) => {
                let looks = row
                    .runs()
                    .iter()
                    .flat_map(|run| std::iter::repeat_n(run.style(), run.characters()));
                let cells = row.text().chars().zip(looks);
                Row::new(
                    cells
                        .map(|(character, look)| Cell::new(character).styled(look))
                        .collect(),
                )
                .wrapping()
            }
        })
        .collect()
}

// What each row of the screen holds, as text, top first.
pub(crate) fn text(screen: &ScreenBuffer) -> Vec<String> {
    screen
        .rows()
        .iter()
        .map(|row| row.cells().iter().map(|cell| cell.character()).collect())
        .collect()
}

pub(crate) fn characters(screen: &ScreenBuffer, row: usize) -> Vec<char> {
    screen.rows()[row]
        .cells()
        .iter()
        .copied()
        .map(Cell::character)
        .collect()
}

// One thing that happened, with the screen as it was when the feed
// told of it: its rows and which screen was in front.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Told {
    pub(crate) happened: Happened,
    pub(crate) rows: Vec<String>,
    pub(crate) in_front: Screen,
}

// Feeds every byte, and gives each thing told with the screen read
// at that step.
pub(crate) fn told(screen: &mut ScreenBuffer, bytes: &[u8]) -> Vec<Told> {
    let mut all = Vec::new();
    let mut feed = screen.feed(bytes);
    while let Some(happened) = feed.step() {
        all.push(Told {
            happened,
            rows: text(feed.screen()),
            in_front: feed.screen().in_front(),
        });
    }
    all
}

// Either word that rows above the screen go unless they are lifted:
// more wait than may, or the byte that comes next takes them all.
pub(crate) fn rows_go(happened: &Happened) -> bool {
    matches!(happened, Happened::RowsWait | Happened::RowsGoNext)
}

// Feeds every byte, and gives what happened in them.
pub(crate) fn happened(screen: &mut ScreenBuffer, bytes: &[u8]) -> Vec<Happened> {
    told(screen, bytes)
        .into_iter()
        .map(|told| told.happened)
        .collect()
}

// The one thing that happened in `bytes`, with the first row of the
// screen as it was then.
pub(crate) fn one(screen: &mut ScreenBuffer, bytes: &[u8]) -> (Happened, String) {
    let mut all = told(screen, bytes);
    assert_eq!(all.len(), 1, "one thing happens in these bytes: {all:?}");
    let only = all.remove(0);
    (only.happened, only.rows[0].clone())
}

// An OSC ended by a bell.
pub(crate) fn osc(payload: &[u8]) -> Happened {
    Happened::Osc {
        payload: payload.to_vec(),
        ended: OscEnd::Bell,
    }
}

// An OSC ended by ST, or cut short, which the parser tells the same.
pub(crate) fn osc_st(payload: &[u8]) -> Happened {
    Happened::Osc {
        payload: payload.to_vec(),
        ended: OscEnd::St,
    }
}

pub(crate) fn set(title: &str) -> Happened {
    Happened::Titled(Title::Set(Some(title.to_owned())))
}

pub(crate) fn replied(bytes: &[u8]) -> Happened {
    Happened::Replied(bytes.to_vec())
}
