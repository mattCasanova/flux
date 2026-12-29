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
        scrollback.keep(&feed.lift());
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
