// Rows that went past the screen's bound with nobody having lifted
// them: kept nowhere. The terminal lifts each time the screen says
// rows wait, so there should be none, and one is a fault to say.
//
// It is said once an episode and not once a row: at the first feed
// or new size that lost rows, with how many, and no more while
// each one after it loses more. Those are counted, and said when
// one comes that loses none.
#[derive(Debug, Default)]
pub(crate) struct Lost {
    // The screen's count when it was last looked at.
    seen: usize,
    // Lost since the episode's line was written.
    since: usize,
    said: bool,
}

impl Lost {
    // `total` is the screen's own count of the rows it has lost
    // since it was made, looked at after each feed and new size.
    pub(crate) fn look(&mut self, total: usize) {
        let new = total.saturating_sub(self.seen);
        self.seen = total;
        match (new, self.said) {
            (0, false) => {}
            (0, true) => {
                if self.since > 0 {
                    log::error!(
                        "{} more went past the screen's bound unlifted, and {} in no scrollback",
                        counted(self.since),
                        are(self.since)
                    );
                }
                self.since = 0;
                self.said = false;
            }
            (rows, false) => {
                log::error!(
                    "{} went past the screen's bound with no lift before, and {} in no scrollback: said no more until it stops",
                    counted(rows),
                    are(rows)
                );
                self.said = true;
            }
            (rows, true) => self.since += rows,
        }
    }
}

fn counted(rows: usize) -> String {
    if rows == 1 {
        "1 row".to_owned()
    } else {
        format!("{rows} rows")
    }
}

const fn are(rows: usize) -> &'static str {
    if rows == 1 { "is" } else { "are" }
}

#[cfg(test)]
mod tests {
    use flux_testlog::{at, logged};
    use log::Level;

    use super::Lost;

    #[test]
    fn rows_lost_are_an_error_in_the_log_with_their_count_once_an_episode() {
        let mut lost = Lost::default();
        let ((), lines) = logged(|| {
            for total in [0, 0, 3, 10, 11] {
                lost.look(total);
            }
        });
        assert_eq!(
            at(&lines, Level::Error),
            [
                "3 rows went past the screen's bound with no lift before, and are in no scrollback: said no more until it stops"
            ]
        );
        let ((), after) = logged(|| lost.look(11));
        assert_eq!(
            at(&after, Level::Error),
            ["8 rows more went past the screen's bound unlifted, and are in no scrollback"]
        );
        let ((), again) = logged(|| {
            lost.look(11);
            lost.look(12);
            lost.look(12);
        });
        assert_eq!(
            at(&again, Level::Error),
            [
                "1 row went past the screen's bound with no lift before, and is in no scrollback: said no more until it stops"
            ],
            "a new episode is said again, and one that lost no more says no more"
        );
    }

    #[test]
    fn a_terminal_that_loses_no_row_says_nothing() {
        let mut lost = Lost::default();
        let ((), lines) = logged(|| {
            for _ in 0_u8..3 {
                lost.look(0);
            }
        });
        assert!(lines.is_empty(), "{lines:?}");
    }
}
