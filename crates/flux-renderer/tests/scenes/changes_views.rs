//! The columns the changes scenes draw, as the app would hand them
//! over: only the rows on screen.

use flux_renderer::{ChangeMark, ChangesView, ColumnRow, LineKind};

/// A card's header, not selected.
fn header(
    card: usize,
    path: &str,
    mark: ChangeMark,
    counts: (usize, usize),
    collapsed: bool,
) -> ColumnRow {
    ColumnRow::Header {
        card,
        path: path.into(),
        mark,
        added: counts.0,
        removed: counts.1,
        collapsed,
        selected: false,
        note: None,
    }
}

/// A header with a note, folded and with no counts.
fn noted(card: usize, path: &str, mark: ChangeMark, note: &str) -> ColumnRow {
    let mut row = header(card, path, mark, (0, 0), true);
    if let ColumnRow::Header { note: said, .. } = &mut row {
        *said = Some(note.into());
    }
    row
}

/// Line `row` of card `card`.
fn line(
    card: usize,
    row: usize,
    kind: LineKind,
    numbers: (Option<usize>, Option<usize>),
    text: &str,
) -> ColumnRow {
    ColumnRow::Line {
        card,
        row,
        kind,
        old: numbers.0,
        new: numbers.1,
        text: text.into(),
        no_newline: false,
    }
}

const fn both(old: usize, new: usize) -> (Option<usize>, Option<usize>) {
    (Some(old), Some(new))
}

const fn old(number: usize) -> (Option<usize>, Option<usize>) {
    (Some(number), None)
}

const fn new(number: usize) -> (Option<usize>, Option<usize>) {
    (None, Some(number))
}

/// A line of a card as a table gives it: its row in the card, its
/// kind, its old and new numbers, and its text.
type Said = (
    usize,
    LineKind,
    (Option<usize>, Option<usize>),
    &'static str,
);

/// The open card's first hunk.
const FIRST_HUNK: [Said; 6] = [
    (
        1,
        LineKind::Context,
        both(10, 10),
        "    let config = Config::load()?;",
    ),
    (
        2,
        LineKind::Context,
        both(11, 11),
        "    let window = Window::new(&config);",
    ),
    (
        3,
        LineKind::Removed,
        old(12),
        "    let renderer = Renderer::new(window);",
    ),
    (
        4,
        LineKind::Added,
        new(12),
        "    let renderer = Renderer::new(window, &config.font);",
    ),
    (
        5,
        LineKind::Added,
        new(13),
        "    renderer.set_theme(config.theme());",
    ),
    (6, LineKind::Context, both(13, 14), "    run(renderer)"),
];

/// The open card's second hunk, after the fold.
const SECOND_HUNK: [Said; 3] = [
    (
        9,
        LineKind::Context,
        both(55, 56),
        "fn run(renderer: Renderer) {",
    ),
    (10, LineKind::Removed, old(56), "    loop {}"),
    (
        11,
        LineKind::Added,
        new(57),
        "    event_loop::run(renderer)",
    ),
];

/// The rows of card `card` that `table` gives.
fn lines(card: usize, table: &[Said]) -> impl Iterator<Item = ColumnRow> {
    table
        .iter()
        .map(move |&(row, kind, numbers, text)| line(card, row, kind, numbers, text))
}

/// The second card's diff: two hunks with a fold between, a green
/// line, a red line, and a last line with no newline.
fn open_card(card: usize) -> Vec<ColumnRow> {
    let hunk = |text: &str| ColumnRow::Hunk {
        card,
        text: text.into(),
    };
    let mut rows = vec![hunk("@@ -10,6 +10,7 @@ fn main() -> Result<()> {")];
    rows.extend(lines(card, &FIRST_HUNK));
    rows.push(ColumnRow::Fold { card, hidden: 41 });
    rows.push(hunk("@@ -55,3 +56,3 @@"));
    rows.extend(lines(card, &SECOND_HUNK));
    if let Some(ColumnRow::Line { no_newline, .. }) = rows.last_mut() {
        *no_newline = true;
    }
    rows.push(ColumnRow::More {
        card,
        left_out: 120,
    });
    rows
}

/// Two cards: the first folded, the second open.
pub(super) fn two_cards() -> ChangesView {
    let mut rows = vec![
        ColumnRow::Group {
            name: "Not staged".into(),
            count: 2,
        },
        header(
            0,
            "crates/flux-renderer/src/ui/changes.rs",
            ChangeMark::Modified,
            (6, 3),
            true,
        ),
        ColumnRow::Gap,
        header(1, "src/main.rs", ChangeMark::Modified, (3, 2), false),
    ];
    rows.extend(open_card(1));
    ChangesView {
        title: "2 files · +9 \u{2212}5".into(),
        note: None,
        content_rows: rows.len(),
        rows,
        scroll_row: 0,
        digits: 2,
    }
}

/// `view` with card `card` selected.
pub(super) fn with_selected(mut view: ChangesView, card: usize) -> ChangesView {
    for row in &mut view.rows {
        if let ColumnRow::Header {
            card: at, selected, ..
        } = row
        {
            *selected = *at == card;
        }
    }
    view
}

/// A card for each note a card can have, under a note for the whole
/// column.
pub(super) fn notes_view() -> ChangesView {
    let rows = vec![
        noted(0, "src/app.rs", ChangeMark::Modified, "reading…"),
        ColumnRow::Gap,
        noted(1, "resources/icons/flux.png", ChangeMark::Added, "binary"),
        ColumnRow::Gap,
        noted(2, "Cargo.lock", ChangeMark::Modified, "too large"),
        ColumnRow::Gap,
        noted(
            3,
            "src/odd.rs",
            ChangeMark::Conflicted,
            "git said: fatal: bad object HEAD",
        ),
    ];
    ChangesView {
        title: "4 files".into(),
        note: Some("This repository has a filter Flux did not run: lfs".into()),
        content_rows: rows.len(),
        rows,
        scroll_row: 0,
        digits: 2,
    }
}

/// The three groups, with every mark among them.
pub(super) fn groups_view() -> ChangesView {
    let group = |name: &str, count| ColumnRow::Group {
        name: name.into(),
        count,
    };
    let rows = vec![
        group("Not staged", 3),
        header(0, "src/lib.rs", ChangeMark::Modified, (1, 1), true),
        header(1, "src/old.rs", ChangeMark::Deleted, (0, 40), true),
        header(2, "src/link", ChangeMark::TypeChanged, (1, 1), true),
        ColumnRow::Gap,
        group("New", 1),
        header(3, "notes/todo.md", ChangeMark::Untracked, (12, 0), true),
        ColumnRow::Gap,
        group("Staged", 4),
        header(4, "src/fresh.rs", ChangeMark::Added, (30, 0), true),
        header(5, "src/moved.rs", ChangeMark::Renamed, (0, 0), true),
        header(6, "src/twin.rs", ChangeMark::Copied, (2, 0), true),
        header(7, "src/merge.rs", ChangeMark::Conflicted, (5, 5), true),
    ];
    ChangesView {
        title: "8 files · +51 \u{2212}47".into(),
        note: None,
        content_rows: rows.len(),
        rows,
        scroll_row: 0,
        digits: 2,
    }
}

/// A path too long for its header, a line with wide characters, and
/// one too long for the column.
pub(super) fn long_view() -> ChangesView {
    let path = "crates/flux-app/src/app/changes_pane/a/folder/deep/enough/that/no/column/holds/it/cards.rs";
    let long = "    let message = format!(\"{} of {} files read, {} lines added and {} removed, in {} ms\", read, total, added, removed, ms);";
    let rows = vec![
        header(0, path, ChangeMark::Modified, (2, 1), true),
        ColumnRow::Gap,
        header(
            1,
            "docs/\u{65e5}\u{672c}\u{8a9e}.md",
            ChangeMark::Modified,
            (2, 1),
            false,
        ),
        ColumnRow::Hunk {
            card: 1,
            text: "@@ -1,3 +1,4 @@".into(),
        },
        line(
            1,
            1,
            LineKind::Removed,
            old(1),
            "# \u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{66f8}",
        ),
        line(
            1,
            2,
            LineKind::Added,
            new(1),
            "# \u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{66f8}\u{3001}\u{65b0}\u{3057}\u{3044}\u{7248} \u{1f389}",
        ),
        line(1, 3, LineKind::Added, new(2), long),
        line(
            1,
            4,
            LineKind::Context,
            both(2, 3),
            "Flux \u{306f}\u{9ad8}\u{901f}\u{306a}\u{7aef}\u{672b}\u{3067}\u{3059}\u{3002}",
        ),
    ];
    ChangesView {
        title: "2 files · +4 \u{2212}2".into(),
        note: None,
        content_rows: rows.len(),
        rows,
        scroll_row: 0,
        digits: 2,
    }
}

/// Numbers past 9999 in columns the view says are four digits wide:
/// 10000 and the largest number there is, each cut from its left.
pub(super) fn numbers_view() -> ChangesView {
    let mut rows = vec![
        header(0, "src/big.rs", ChangeMark::Modified, (3, 1), false),
        ColumnRow::Hunk {
            card: 0,
            text: "@@ -9998,3 +9998,5 @@".into(),
        },
    ];
    rows.extend(lines(0, &BIG_NUMBERS));
    ChangesView {
        title: "1 file · +3 \u{2212}1".into(),
        note: None,
        content_rows: rows.len(),
        rows,
        scroll_row: 0,
        digits: 4,
    }
}

/// The lines of [`numbers_view`].
const BIG_NUMBERS: [Said; 5] = [
    (1, LineKind::Context, both(9_998, 9_998), "let a = 1;"),
    (2, LineKind::Removed, old(9_999), "let b = 2;"),
    (3, LineKind::Added, new(9_999), "let b = 3;"),
    (4, LineKind::Added, new(10_000), "let c = 4;"),
    (5, LineKind::Added, new(usize::MAX), "let d = 5;"),
];

/// Scrolled down into the second card: its header is off the top,
/// and the scrollbar shows where the rows are.
pub(super) fn scrolled_view() -> ChangesView {
    let mut all = two_cards().rows;
    all.push(ColumnRow::Gap);
    all.push(header(2, "src/later.rs", ChangeMark::Added, (40, 0), false));
    for row in 1..=40 {
        all.push(line(2, row, LineKind::Added, new(row), "    // a new line"));
    }
    let content_rows = all.len();
    let scroll_row = 6;
    ChangesView {
        title: "3 files · +49 \u{2212}5".into(),
        note: None,
        rows: all.into_iter().skip(scroll_row).collect(),
        content_rows,
        scroll_row,
        digits: 2,
    }
}

/// The text of the pane beside a column.
pub(super) fn beside_rows() -> Vec<&'static str> {
    vec![
        "~/src/flux master",
        "\u{276f} cargo test -p flux-renderer",
        "   Compiling flux-renderer v0.6.0",
        "    Finished `test` profile in 4.21s",
        "test result: ok. 107 passed; 0 failed",
        "",
        "~/src/flux master",
        "\u{276f} git status --short",
        " M src/main.rs",
        " M crates/flux-renderer/src/ui/changes.rs",
    ]
}
