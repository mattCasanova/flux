use flux_blocks::{Line, Scrollback};
use flux_cells::Row;

use crate::blocks::{ENDED, ids, rows, said, start};
use crate::helpers::{Dice, wrapping};

// Lines that wait above a screen, counted as if kept
// (`Scrollback::count_waiting`) and kept later, or never: whoever
// reads the scrollback after they are kept reads what it would have
// held had each been kept as it came.

const BUDGETS: [usize; 5] = [1, 2, 5, 30, 1_000];

// One that keeps each line as it comes, and one that leaves lines
// waiting and keeps them when a mark comes or the dice say.
struct Two {
    early: Scrollback,
    late: Scrollback,
    waiting: Vec<Row>,
    number: usize,
}

impl Two {
    fn new(budget: usize) -> Self {
        Self {
            early: Scrollback::new(budget),
            late: Scrollback::new(budget),
            waiting: Vec::new(),
            number: 0,
        }
    }

    // So many lines of one row leave the screen.
    fn lines_come(&mut self, count: usize) {
        for _ in 0..count {
            self.number += 1;
            let row = Row::from(self.number.to_string().as_str());
            self.early.keep(std::slice::from_ref(&row));
            self.waiting.push(row);
        }
        assert!(self.late.lets_lines_wait());
        let waiting = &mut self.waiting;
        let held = self.late.count_waiting(waiting.len(), |lines| {
            drop(waiting.drain(..lines));
            lines
        });
        assert!(held, "every line asked for was let go");
        assert!(
            self.late.lines().len() + self.waiting.len() <= self.late.budget(),
            "the budget is held with those that wait counted"
        );
        self.have_the_same_blocks();
    }

    fn are_kept(&mut self) {
        self.late.keep(&self.waiting);
        self.waiting.clear();
        assert_eq!(said(&self.late), said(&self.early));
        self.have_the_same_blocks();
    }

    // Also while lines wait: which blocks there are is told by the
    // count, and not by which lines are made.
    fn have_the_same_blocks(&self) {
        assert_eq!(ids(&self.late), ids(&self.early));
        assert_eq!(self.late.last_ended(), self.early.last_ended());
        assert_eq!(self.late.running(), self.early.running());
        assert_eq!(self.late.newest_prompt(), self.early.newest_prompt());
    }

    // A mark of a shell: every line that waits is kept first.
    fn mark(&mut self, dice: &mut Dice) {
        self.are_kept();
        let which = dice.roll(3);
        for kept in [&mut self.early, &mut self.late] {
            match which {
                0 => start(kept, &["$"], "run"),
                1 => kept.end(&rows(&["end"]), ENDED),
                _ => kept.start_prompt(0, None),
            }
        }
        self.are_kept();
    }
}

#[test]
fn lines_counted_while_they_wait_and_kept_later_are_as_if_kept_when_they_came() {
    for seed in 0..200 {
        let mut dice = Dice::new(seed);
        let mut two = Two::new(BUDGETS[dice.roll(BUDGETS.len())]);
        for _ in 0..80_usize {
            match dice.roll(8) {
                0 => two.mark(&mut dice),
                1 => two.are_kept(),
                2 => two.lines_come(dice.roll(3 * two.late.budget())),
                _ => two.lines_come(dice.roll(4)),
            }
        }
        two.are_kept();
    }
}

// What waits is newer than every line kept, so the kept go first, and
// of those that wait only as many as are over.
#[test]
fn past_the_budget_the_lines_kept_go_first_and_then_the_oldest_that_wait() {
    let mut kept = Scrollback::new(5);
    kept.keep(&rows(&["a", "b", "c"]));
    let mut asked = Vec::new();
    assert!(kept.count_waiting(2, |lines| {
        asked.push(lines);
        lines
    }));
    assert!(kept.count_waiting(4, |lines| {
        asked.push(lines);
        lines
    }));
    assert_eq!(texts(&kept), ["c"], "two went, for the four that wait");
    assert!(kept.count_waiting(7, |lines| {
        asked.push(lines);
        lines
    }));
    assert_eq!(texts(&kept), [""; 0]);
    assert_eq!(asked, [2], "and two of the seven that wait");
}

fn texts(kept: &Scrollback) -> Vec<&str> {
    kept.lines().map(Line::text).collect()
}

// Whoever cannot let them all go is told so, and must hand over what
// waits: kept, the oldest go as they always did.
#[test]
fn where_fewer_are_let_go_than_asked_the_budget_is_not_held() {
    let mut kept = Scrollback::new(3);
    assert!(!kept.count_waiting(9, |_| 4));
    assert!(!kept.count_waiting(5, |_| 0));
    kept.keep(&rows(&["1", "2", "3", "4", "5"]));
    assert_eq!(texts(&kept), ["3", "4", "5"]);
}

#[test]
fn no_line_waits_where_none_is_kept_or_the_last_kept_has_no_end() {
    assert!(!Scrollback::new(0).lets_lines_wait());
    let mut kept = Scrollback::new(9);
    assert_eq!(kept.budget(), 9);
    assert!(kept.lets_lines_wait());
    kept.keep(&[Row::from("whole")]);
    assert!(kept.lets_lines_wait());
    kept.keep(&[wrapping("open")]);
    assert!(!kept.lets_lines_wait());
    kept.keep(&[Row::from(", ended")]);
    assert!(kept.lets_lines_wait());
}

// A block is begun for the lines that wait, as for lines kept: its id
// is the one it would have had.
#[test]
fn lines_that_wait_after_a_command_ended_have_their_block_at_once() {
    let mut early = Scrollback::new(100);
    let mut late = Scrollback::new(100);
    for kept in [&mut early, &mut late] {
        start(kept, &["$"], "ls");
        kept.end(&rows(&["a"]), ENDED);
    }
    early.keep(&rows(&["b"]));
    assert!(late.count_waiting(1, |lines| lines));
    for kept in [&mut early, &mut late] {
        start(kept, &["$"], "cd");
    }
    late.keep(&[]);
    assert_eq!(ids(&late), ids(&early));
}
