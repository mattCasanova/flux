use flux_core_screenbuffer::{Cell as CoreCell, ScreenBuffer as Core};

// The rows of the screen in front and those that wait above it, as
// one run of rows counted from the oldest: a row's number then does
// not change as rows leave the screen's top.

pub(crate) fn held(core: &Core) -> usize {
    core.rows().waiting()
}

pub(crate) const fn on_screen(core: &Core) -> usize {
    core.rows().on_screen()
}

pub(crate) fn total(core: &Core) -> usize {
    held(core) + on_screen(core)
}

pub(crate) const fn columns(core: &Core) -> usize {
    core.rows().columns()
}

pub(crate) fn cursor_row(core: &Core) -> usize {
    held(core) + core.cursor().row
}

pub(crate) fn cells(core: &Core, row: usize) -> &[CoreCell] {
    let rows = core.rows();
    let waiting = rows.waiting();
    let found = match row.checked_sub(waiting) {
        Some(on_screen) => rows.cells(on_screen),
        None => rows.waiting_cells(row),
    };
    found.unwrap_or_else(|| {
        log::error!(
            "row {row} was asked for where {} are held: it is read as empty",
            waiting + rows.on_screen()
        );
        &[]
    })
}

// Whether a row's line goes on in the row under it, which its last
// cell says: what is asked here is what a new width then goes by.
pub(crate) fn wraps(theirs: &[CoreCell]) -> bool {
    theirs.last().is_some_and(|last| last.wraps())
}

pub(crate) fn row_wraps(core: &Core, row: usize) -> bool {
    wraps(cells(core, row))
}

pub(crate) fn line_ends(core: &Core, from: usize, to: usize) -> usize {
    (from..to).filter(|row| !row_wraps(core, *row)).count()
}

pub(crate) fn line_start(core: &Core, row: usize) -> usize {
    row - (0..row)
        .rev()
        .take_while(|above| row_wraps(core, *above))
        .count()
}
