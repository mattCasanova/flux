use flux_blocks::Scrollback;
use flux_screenbuffer::Feed;

// What is done with the rows that have left the screen's top, each
// time the screen says more wait than may and at the end of each
// feed. Until now each was made into a line kept there and then, and
// in a flood most were lines the scrollback let go again unread: to
// make them was most of what a flood cost.
//
// So they are left where they are, above the screen, and made into
// lines only when a line is asked for (`Output::make_lines`). Until
// then they are counted as if kept, so the scrollback holds its
// length at every feed as it always did, and whatever tells which
// lines are still there tells the same. Past that length the oldest
// that wait go unmade, and that is the saving.
//
// They are made at once, as before, wherever leaving them would show:
// `may_wait` is whoever holds the screen saying it would not. And
// wherever it would save nothing: the scrollback is long enough to
// keep every line a screen may have waiting, so each would be made
// in the end.
pub(crate) fn tend(feed: &mut Feed<'_>, scrollback: &mut Scrollback, may_wait: bool) {
    if !(may_wait && are_left(feed, scrollback)) {
        scrollback.keep_lifted(&feed.lift());
    }
}

// True where the rows that wait were left there, with the lines among
// them counted and the oldest let go past what the scrollback keeps.
fn are_left(feed: &mut Feed<'_>, scrollback: &mut Scrollback) -> bool {
    let Some(waiting) = feed.waiting() else {
        return false;
    };
    if !scrollback.lets_lines_wait() || !waiting.are_worth_leaving(scrollback.budget()) {
        return false;
    }
    scrollback.count_waiting(waiting.lines(), |lines| feed.let_go(lines))
        && feed.waiting().is_some_and(|left| left.may_stay())
}

#[cfg(test)]
mod tests {
    use flux_blocks::Scrollback;
    use flux_cells::Row;
    use flux_math::GridSize;
    use flux_screenbuffer::ScreenBuffer;

    use super::tend;

    const SIZE: GridSize = GridSize {
        columns: 10,
        rows: 4,
    };
    // As many rows may be left above a screen of this width.
    const MAY_WAIT: usize = 18_000;

    // A screen that these lines were written to and nothing lifted
    // from: the last three are on it still, over the cursor's row.
    fn written(lines: &[(usize, &str)]) -> ScreenBuffer {
        let mut screen = ScreenBuffer::with_rows_waiting(SIZE);
        for (count, line) in lines {
            let bytes = format!("{line}\r\n").repeat(*count);
            let mut feed = screen.feed(bytes.as_bytes());
            while feed.step().is_some() {}
        }
        assert_eq!(screen.lost(), 0);
        screen
    }

    // How many rows are above the screen and how many lines are kept,
    // once tended.
    fn tended(screen: &mut ScreenBuffer, kept: &mut Scrollback, may_wait: bool) -> (usize, usize) {
        tend(&mut screen.feed(&[]), kept, may_wait);
        (screen.above(usize::MAX).len(), kept.lines().len())
    }

    #[test]
    fn rows_are_left_unmade_and_the_oldest_go_past_what_is_kept() {
        let mut screen = written(&[(100, "short")]);
        let mut kept = Scrollback::new(40);
        assert_eq!(tended(&mut screen, &mut kept, true), (40, 0));
        // Where leaving them would show, they are made.
        assert_eq!(tended(&mut screen, &mut kept, false), (0, 40));
    }

    #[test]
    fn they_are_made_where_more_lines_are_kept_than_could_all_wait() {
        for (budget, left) in [(MAY_WAIT, (97, 0)), (MAY_WAIT + 1, (0, 97))] {
            let mut screen = written(&[(100, "short")]);
            let mut kept = Scrollback::new(budget);
            assert_eq!(tended(&mut screen, &mut kept, true), left, "{budget}");
        }
    }

    #[test]
    fn they_are_made_after_a_line_kept_open_and_where_no_line_is_kept() {
        let mut screen = written(&[(100, "short")]);
        let mut open = Scrollback::new(40);
        open.keep(&[Row::from("no end").wrapping()]);
        // Ninety-seven rows, the first the end of the line kept open.
        assert_eq!(tended(&mut screen, &mut open, true), (0, 40));

        let mut again = written(&[(100, "short")]);
        let mut none = Scrollback::new(0);
        assert_eq!(tended(&mut again, &mut none, true), (0, 0));
    }

    // Short lines and then lines of three rows: as many lines as are
    // kept could all wait, as long as those are. But the oldest that
    // go are the short ones, and what is left is more rows than may
    // wait.
    #[test]
    fn they_are_made_where_more_rows_are_left_than_may_wait_once_the_oldest_went() {
        let long = "three rows of ten characters..";
        let mut screen = written(&[(7_000, "short"), (4_200, long), (3, "last")]);
        assert_eq!(screen.above(usize::MAX).len(), 7_000 + 3 * 4_200);
        let mut kept = Scrollback::new(10_000);
        assert_eq!(tended(&mut screen, &mut kept, true), (0, 10_000));
    }
}
