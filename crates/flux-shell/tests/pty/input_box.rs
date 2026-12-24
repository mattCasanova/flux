// The box at a pane's foot, by a real zsh's marks.

use flux_paneframe::{BoxStands, PaneFrame};
use flux_shell::submit_bytes;

use crate::running::{Zsh, is_start};

// A command that waits does so for a file: a key would be shown.
const HOSTILE: &str = "unset HISTFILE\nPS1=$'top\\n%~ > '\nRPS1='right'
waits() { until [[ -e go ]]; do sleep 0.01; done }\n";
const OPEN: Option<BoxStands> = Some(BoxStands::Open);
const DIM: Option<BoxStands> = Some(BoxStands::Dim);

// Nothing the pane shows is changed by it.
fn frame(zsh: &mut Zsh) -> PaneFrame {
    let _answers = zsh.pane.feed(b"\x1b[m");
    zsh.pane.latest().frame.expect("a frame after a feed")
}

fn seen(zsh: &mut Zsh) -> (Option<BoxStands>, Vec<String>) {
    let frame = frame(zsh);
    let text = |row: &flux_cells::Row| -> String {
        row.cells().iter().map(|cell| cell.character()).collect()
    };
    let mut rows: Vec<String> = frame.rows().iter().map(text).collect();
    while rows.pop_if(|row| row.is_empty()).is_some() {}
    (frame.input_box().map(|room| room.stands), rows)
}

fn runs(zsh: &mut Zsh, line: &str) {
    zsh.send(submit_bytes(1, line.as_bytes(), None));
    zsh.until("its start", |zsh| {
        zsh.moments.last().is_some_and(|last| is_start(&last.mark))
    });
}

#[test]
fn a_box_is_open_at_a_prompt_with_none_of_it_above_and_dim_while_a_command_runs() {
    let Some(mut zsh) = Zsh::over_a_box(HOSTILE) else {
        return;
    };
    assert_eq!(seen(&mut zsh), (OPEN, vec![]));
    assert_eq!(frame(&mut zsh).strips(), []);
    runs(&mut zsh, "print one; waits; print two");
    zsh.until("its output", |zsh| zsh.rows().contains(&"one".to_owned()));
    let line = "print one; waits; print two".to_owned();
    let (stands, rows) = seen(&mut zsh);
    assert_eq!(
        (stands, &rows[..2]),
        (DIM, &[line.clone(), "one".to_owned()][..])
    );
    std::fs::write(zsh.home().join("go"), "").expect("a file is written");
    zsh.until_prompts(2);
    let (stood, after) = seen(&mut zsh);
    assert_eq!(
        (stood, after.last().map(String::as_str)),
        (OPEN, Some("two"))
    );
    assert_eq!(after[0], line);
}

#[test]
fn a_second_prompt_and_a_tall_listing_take_the_box_as_they_should() {
    let Some(mut zsh) = Zsh::over_a_box(HOSTILE) else {
        return;
    };
    zsh.send(submit_bytes(1, b"for i in {1..60}", None));
    zsh.until_shown("for>");
    zsh.more_comes();
    let (stands, rows) = seen(&mut zsh);
    assert_eq!(stands, DIM);
    assert_eq!(rows, ["for i in {1..60}", "for>"]);
    zsh.send("do print row $i; done; waits\r");
    zsh.until_shown("row 60");
    let (stood, listed) = seen(&mut zsh);
    assert_eq!(
        (stood, listed.last().map(String::as_str)),
        (None, Some("row 60"))
    );
    std::fs::write(zsh.home().join("go"), "").expect("a file is written");
    zsh.until_prompts(2);
    assert_eq!(seen(&mut zsh).0, OPEN);
}

// A job's words come at the prompt, and are not under the box.
#[test]
fn a_jobs_notice_at_an_open_prompt_is_in_view() {
    let Some(mut zsh) = Zsh::over_a_box(HOSTILE) else {
        return;
    };
    zsh.run("setopt notify; sleep 0.2 &");
    zsh.until_shown("done");
    zsh.more_comes();
    let (stands, rows) = seen(&mut zsh);
    assert_eq!(stands, OPEN);
    assert!(rows.iter().any(|row| row.contains("done")), "{rows:?}");
}
