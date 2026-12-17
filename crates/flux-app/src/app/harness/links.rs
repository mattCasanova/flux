//! Links: cmd-click opens what is under the pointer.

use std::sync::{Arc, Mutex};

use flux_types::num;
use winit::dpi::PhysicalPosition;
use winit::keyboard::ModifiersState;

use super::test_app::{PROMPT, RUNNING, TestApp, finished};

impl TestApp {
    /// Collect what Cmd+clicks hand to the desktop instead of
    /// opening it.
    pub(super) fn catch_opens(&mut self) -> Arc<Mutex<Vec<crate::app::links::Open>>> {
        let opened = Arc::new(Mutex::new(Vec::new()));
        let sink = opened.clone();
        self.app.desktop.opener = Arc::new(move |what| {
            sink.lock().unwrap().push(what.clone());
            Ok(())
        });
        opened
    }

    /// The middle of the cell at (`row`, `col`) of the focused pane's
    /// output, as it is drawn.
    pub(super) fn cell_center(&self, row: usize, col: usize) -> (f64, f64) {
        let metrics = self.app.view.renderer.as_ref().unwrap().cell_metrics();
        // Find it by asking where a known cell is: walk the pane's
        // area until `pixel_to_cell` says this one.
        let pane = self.app.term.mux.focused_pane().unwrap();
        let viewport = pane.viewport;
        let x = f64::from(viewport.x + (num::f32_from_usize(col) + 0.5) * metrics.width);
        let mut y = f64::from(viewport.y + pane.grid_inset) + f64::from(metrics.height) * 0.5;
        #[expect(
            clippy::while_float,
            reason = "walks down the pane a cell's height at a time; the bound is the pane's bottom edge in pixels, not a count"
        )]
        while y < f64::from(viewport.y + viewport.height) {
            let at = self.app.pixel_to_cell(PhysicalPosition::new(x, y));
            if at.is_some_and(|cell| cell.row == row && cell.col == col) {
                return (x, y);
            }
            y += f64::from(metrics.height);
        }
        panic!("cell ({row}, {col}) is not on screen");
    }

    fn cmd_click(&mut self, x: f64, y: f64) {
        self.move_to(x, y);
        self.app.modifiers = ModifiersState::SUPER;
        self.mouse_down();
        self.mouse_up();
        self.app.modifiers = ModifiersState::empty();
    }
}

/// A URL in output is underlined, and Cmd+click hands it to the
/// desktop and says so; a plain click does not. A path that exists
/// opens in the editor, a folder is shown, and a word that names
/// nothing opens nothing.
#[test]
fn cmd_click_opens_the_link_under_the_pointer() {
    use crate::app::links::Open;
    let Some(mut t) = TestApp::new() else { return };
    let folder = std::env::temp_dir().join(format!("flux-click-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("src/main.rs"), "x").unwrap();
    t.cd(0, &folder);
    let opened = t.catch_opens();
    t.feed(0, RUNNING);
    t.feed(
        0,
        b"see https://example.com/docs. and src/main.rs:42:7 or src or nope.rs\r\n",
    );
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);

    // Underlined, to the last character of the URL and no further.
    let grid = t.app.term.pane_mut().unwrap().terminal.grid_snapshot();
    let link = grid.links.first().expect("a link").clone();
    assert_eq!(link.target, "https://example.com/docs");
    let (row, first_col) = link.cells[0];
    let underlined = |col| {
        grid.get(row, col)
            .flags
            .contains(flux_types::CellFlags::UNDERLINE)
    };
    assert!(underlined(first_col) && underlined(first_col + 23));
    assert!(
        !underlined(first_col + 24),
        "the full stop is not the link's"
    );

    // A plain click opens nothing.
    let (x, y) = t.cell_center(row, first_col + 5);
    t.click(x, y);
    assert!(opened.lock().unwrap().is_empty());

    t.cmd_click(x, y);
    assert_eq!(
        opened.lock().unwrap().as_slice(),
        [Open::Url("https://example.com/docs".into())]
    );
    assert_eq!(
        t.notice_text(),
        "opening example.com — https://example.com/docs",
        "the host first"
    );

    // `src/main.rs:42:7` starts 4 after the URL's full stop and "and".
    let path_col = first_col + 24 + 1 + 4 + 2;
    let (x, y) = t.cell_center(row, path_col);
    t.cmd_click(x, y);
    let (x, y) = t.cell_center(row, path_col + 20);
    t.cmd_click(x, y);
    let (x, y) = t.cell_center(row, path_col + 27);
    t.cmd_click(x, y);
    assert_eq!(
        opened.lock().unwrap()[1..],
        [
            Open::File(folder.join("src/main.rs")),
            Open::Folder(folder.join("src")),
        ],
        "a file, a folder, and nothing for a word that names nothing"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

/// A link a program marked itself (OSC 8) opens where it leads, which
/// is what the notice names; one that leads somewhere Flux does not
/// open is refused, and said. A program that asked for the mouse is
/// sent nothing of a Cmd+click on a link.
#[test]
fn a_marked_link_opens_where_it_leads_or_not_at_all() {
    use crate::app::links::Open;
    let Some(mut t) = TestApp::new() else { return };
    let opened = t.catch_opens();
    t.feed(0, RUNNING);
    t.feed(0, b"\x1b[?1049h\x1b[?1000h\x1b[?1006h\x1b[H");
    t.feed(
        0,
        b"\x1b]8;;https://real.example/x\x1b\\click here\x1b]8;;\x1b\\ \
\x1b]8;;javascript:alert(1)\x1b\\safe.example\x1b]8;;\x1b\\ plain",
    );
    let sent = t.written(0);
    let (x, y) = t.cell_center(0, 2);
    t.cmd_click(x, y);
    assert_eq!(
        opened.lock().unwrap().as_slice(),
        [Open::Url("https://real.example/x".into())]
    );
    assert_eq!(
        t.notice_text(),
        "opening real.example — https://real.example/x"
    );

    let (x, y) = t.cell_center(0, 13);
    t.cmd_click(x, y);
    assert_eq!(opened.lock().unwrap().len(), 1, "nothing more was opened");
    assert!(
        t.notice_text()
            .starts_with("not opened: javascript:alert(1)"),
        "{:?}",
        t.notice_text()
    );
    assert_eq!(t.written(0), sent, "the program was sent the clicks");

    // A `file:` link is a path here or nothing. With a host in it
    // the desktop would drop the host and open the path as if it had
    // been double-clicked: it is never handed over. And a link that
    // reads as one site and leads to another is refused.
    let app = if cfg!(target_os = "macos") {
        "/System/Applications/Calculator.app"
    } else {
        "/usr/bin"
    };
    t.feed(
        0,
        format!("\r\nfile://evil.example{app} file://localhost:1{app}").as_bytes(),
    );
    t.feed(
        0,
        b"\x1b[7;1H\x1b]8;;https://evil.example/x\x1b\\https://bank.example/login\x1b]8;;\x1b\\",
    );
    let before = t.written(0);
    for (row, col, says) in [
        (1, 3, "is not a file here"),
        (1, 60, "is not a file here"),
        (6, 3, "it says bank.example but leads to evil.example"),
    ] {
        let (x, y) = t.cell_center(row, col);
        t.cmd_click(x, y);
        assert_eq!(opened.lock().unwrap().len(), 1, "something was opened");
        assert!(t.notice_text().contains(says), "{:?}", t.notice_text());
    }
    assert_eq!(t.written(0), before);

    // Where there is no link, Cmd+click is a click like any other.
    let (x, y) = t.cell_center(0, 25);
    t.cmd_click(x, y);
    assert_ne!(t.written(0), sent, "the program did not get its click");
}

/// What a shell set up by Flux prints for a prompt: a blank row for
/// the heading, then the marks with nothing between.
const NO_PROMPT: &[u8] = b"\r\n\x1b]133;A\x1b\\\x1b]133;B\x1b\\";

/// A block Flux heads, scrolled into its output, has its heading and
/// command pinned over the top two rows: a link on either is under
/// them, and a Cmd+click there opens nothing; the row under them is
/// clicked as ever.
#[test]
fn a_link_under_a_pinned_heading_is_not_clicked() {
    use crate::app::links::Open;
    let Some(mut t) = TestApp::bare() else { return };
    t.app.new_tab();
    let opened = t.catch_opens();
    t.feed(0, NO_PROMPT);
    t.type_text("links");
    t.key(winit::keyboard::NamedKey::Enter);
    let lines: String = (0..80)
        .map(|i| format!("https://example.com/{i}\r\n"))
        .collect::<Vec<_>>()
        .concat();
    t.feed(
        0,
        format!("links\r\n\x1b]133;C\x1b\\{lines}\x1b]133;D;0\x1b\\").as_bytes(),
    );
    t.feed(0, NO_PROMPT);
    t.app.scroll_terminal(20);
    t.app.update_display();
    let grid = t.app.term.pane_mut().unwrap().terminal.grid_snapshot();
    let sticky = grid
        .sticky_header
        .as_ref()
        .expect("the block's header is pinned");
    assert_eq!((sticky.heading.is_some(), sticky.rows()), (true, 2));
    assert!(
        grid.links.iter().all(|link| link.cells[0].0 >= 2),
        "no link is listed under the pinned rows: {:?}",
        grid.links
    );
    let link = grid.links.iter().find(|link| link.cells[0].0 == 2);
    let open = link.expect("a link on the row").target.clone();
    let (x, y) = t.cell_center(1, 2);
    t.cmd_click(x, y);
    assert!(
        opened.lock().unwrap().is_empty(),
        "nothing opens under the pinned command"
    );
    let (x, y) = t.cell_center(2, 2);
    t.cmd_click(x, y);
    assert_eq!(opened.lock().unwrap().as_slice(), [Open::Url(open)]);
}
