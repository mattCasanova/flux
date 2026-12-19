//! The tracker's rows: spans opened, closed, redrawn and pruned
//! as the marks and the scrollback come.

use super::*;

#[test]
fn full_cycle_records_rows() {
    let mut t = SpanTracker::new();
    t.prompt_start(10);
    t.prompt_end(11, 2);
    assert_eq!(t.live_prompt(), Some((10, 11)));
    t.output_start(12, Instant::now(), None);
    assert_eq!(t.live_prompt(), None, "command running — no live prompt");
    t.command_end(20, Some(1), Instant::now());
    let span = t.spans().next().copied().expect("one span");
    assert_eq!(span.prompt_start, 10);
    assert_eq!(span.prompt_end, Some((11, 2)));
    assert_eq!(span.output_start, Some(12));
    assert_eq!(span.end, Some(20));
    assert_eq!(span.exit_code, Some(1));
    assert_eq!(span.header_end(), 12);
}

#[test]
fn prompt_redraw_replaces_live_span() {
    let mut t = SpanTracker::new();
    t.prompt_start(5);
    t.prompt_end(5, 4);
    // SIGWINCH redraw: A again without C in between.
    t.prompt_start(7);
    t.prompt_end(7, 4);
    assert_eq!(t.spans().count(), 1);
    assert_eq!(t.live_prompt(), Some((7, 7)));
}

#[test]
fn empty_enter_closes_a_headerless_cycle() {
    let mut t = SpanTracker::new();
    t.prompt_start(0);
    t.prompt_end(0, 2);
    t.command_end(1, Some(0), Instant::now()); // precmd after an empty Enter
    t.prompt_start(1);
    assert_eq!(t.spans().count(), 2);
    let first = t.spans().next().unwrap();
    assert!(first.is_closed());
    assert_eq!(first.header_end(), 1, "header spans the prompt row only");
    assert_eq!(t.live_prompt(), Some((1, 1)));
}

#[test]
fn stray_d_before_any_prompt_is_ignored() {
    let mut t = SpanTracker::new();
    t.command_end(0, Some(0), Instant::now());
    assert_eq!(t.spans().count(), 0);
}

#[test]
fn abs_and_line_round_trip_across_history_growth() {
    let mut t = SpanTracker::new();
    // Marker on screen line 3 with 10 lines of history.
    let abs = t.abs(10, 3);
    assert_eq!(abs, 13);
    // 5 more lines pushed: history 15, the same content is now line -2.
    assert_eq!(t.line(15, abs), -2);
    // 4 lines dropped off the top: history back to 11, still line -2.
    t.history_dropped(4);
    assert_eq!(t.line(11, abs), -2);
}

#[test]
fn history_cleared_kills_history_spans_keeps_screen_rows() {
    let mut t = SpanTracker::new();
    // Old span entirely in history (rows 0..3), history size 20.
    t.prompt_start(0);
    t.output_start(1, Instant::now(), None);
    t.command_end(3, Some(0), Instant::now());
    // Live prompt on screen line 2 (abs = 22).
    let live = t.abs(20, 2);
    t.prompt_start(live);
    t.history_cleared(20);
    assert_eq!(t.spans().count(), 1, "history span pruned");
    // Screen row keeps its identity: history is now 0, line still 2.
    assert_eq!(t.line(0, live), 2);
}

#[test]
fn reset_and_reflow_drop_everything() {
    let mut t = SpanTracker::new();
    t.prompt_start(0);
    t.output_start(1, Instant::now(), None);
    t.command_end(5, Some(0), Instant::now());
    t.prompt_start(5);
    t.columns_changed();
    assert_eq!(t.spans().count(), 0);
    t.prompt_start(5);
    t.reset(3);
    assert_eq!(t.spans().count(), 0);
    assert_eq!(t.dropped(), 3);
}

#[test]
fn prune_keeps_open_and_partially_retained_spans() {
    let mut t = SpanTracker::new();
    t.prompt_start(0);
    t.output_start(1, Instant::now(), None);
    t.command_end(10, Some(0), Instant::now()); // rows 0..10
    t.prompt_start(10);
    t.output_start(11, Instant::now(), None); // running
    t.history_dropped(5);
    assert_eq!(t.spans().count(), 2, "first span still has rows 5..10");
    t.history_dropped(5);
    assert_eq!(t.spans().count(), 1, "first span gone; running span kept");
}

/// With no command yet, the header runs to one past the row the
/// prompt ended on, or one past its first row.
#[test]
fn a_live_prompts_header_ends_one_past_its_last_row() {
    let mut t = SpanTracker::new();
    t.prompt_start(5);
    assert_eq!(t.spans().next().unwrap().header_end(), 6);
    t.prompt_end(7, 2);
    assert_eq!(t.spans().next().unwrap().header_end(), 8);
}

/// Output that starts after a closed block (no prompt was marked)
/// is a block of its own, with no header; a second start while it
/// runs is not.
#[test]
fn output_after_a_closed_block_starts_a_headerless_one() {
    let mut t = SpanTracker::new();
    t.prompt_start(0);
    t.output_start(1, Instant::now(), None);
    t.command_end(3, Some(0), Instant::now());
    t.output_start(4, Instant::now(), None);
    t.output_start(6, Instant::now(), None);
    let rows: Vec<_> = t
        .spans()
        .map(|s| (s.prompt_start, s.output_start))
        .collect();
    assert_eq!(rows, [(0, Some(1)), (4, Some(4))]);
    assert!(t.spans().last().unwrap().started_at.is_some());
}

/// A block ends where it was closed; an open one, where the next
/// block below it starts; the last open one has no end yet.
#[test]
fn an_open_block_ends_where_the_next_one_starts() {
    let mut t = SpanTracker::new();
    for (prompt, output) in [(0, 1), (5, 6), (9, 10)] {
        t.prompt_start(prompt);
        t.output_start(output, Instant::now(), None);
    }
    let ends = |t: &SpanTracker| -> Vec<_> { t.spans().map(|s| t.effective_end(s)).collect() };
    assert_eq!(ends(&t), [Some(5), Some(9), None]);
    t.command_end(12, Some(0), Instant::now());
    assert_eq!(ends(&t), [Some(5), Some(9), Some(12)]);
}

#[test]
fn lost_tracking_drops_the_blocks_and_keeps_the_count() {
    let mut t = SpanTracker::new();
    t.history_dropped(4);
    t.prompt_start(6);
    t.output_start(7, Instant::now(), None);
    t.tracking_lost();
    assert_eq!((t.spans().count(), t.dropped()), (0, 4));
}

/// Cleared to the live prompt: the prompt's span alone is left.
/// With a command running no span waits at a prompt, and every
/// span goes.
#[test]
fn only_the_live_prompt_is_kept() {
    let mut t = SpanTracker::new();
    t.prompt_start(0);
    t.output_start(1, Instant::now(), None);
    t.command_end(3, Some(0), Instant::now());
    t.prompt_start(3);
    t.prompt_end(4, 2);
    t.keep_only_live_prompt();
    let left: Vec<_> = t.spans().copied().collect();
    assert_eq!(left.len(), 1);
    let kept = (left[0].prompt_start, left[0].prompt_end);
    assert_eq!(kept, (3, Some((4, 2))));
    assert_eq!(t.live_prompt(), Some((3, 4)));
    t.output_start(5, Instant::now(), None);
    t.keep_only_live_prompt();
    assert_eq!(t.spans().count(), 0);
}

/// A closed block goes only when its last row has gone.
#[test]
fn a_block_is_kept_while_its_last_row_is() {
    let mut t = SpanTracker::new();
    t.prompt_start(0);
    t.output_start(1, Instant::now(), None);
    t.command_end(10, Some(0), Instant::now()); // rows 0..=9
    t.history_dropped(9);
    assert_eq!(t.spans().count(), 1, "row 9 is still there");
    t.history_dropped(1);
    assert_eq!(t.spans().count(), 0);
}

/// The count of rewrites rises once for each step that rewrites or
/// removes the spans other than by the scrollback's limit, and not for
/// the scrollback's limit, a wiped history or a prompt drawn again in
/// its place. Wrong builds: a step that forgets to count (a block held
/// across it would be taken for the one now on its row), or one that
/// counts the scrollback's limit (a block that lost its first rows
/// would be dropped from a menu).
#[test]
fn the_count_rises_for_each_rewrite_and_for_nothing_else() {
    let mut t = SpanTracker::new();
    let mut counts = vec![t.anchoring()];
    // A prompt drawn again, the scrollback's limit, a wiped history;
    // then a re-anchoring, a clear, a reset, tracking lost, a width.
    let steps: [fn(&mut SpanTracker); 8] = [
        |t| {
            t.prompt_start(0);
            t.prompt_start(1);
        },
        |t| t.history_dropped(1),
        |t| t.history_cleared(1),
        |t| t.replace_spans(Vec::new()),
        SpanTracker::keep_only_live_prompt,
        |t| t.reset(0),
        SpanTracker::tracking_lost,
        SpanTracker::columns_changed,
    ];
    for step in steps {
        step(&mut t);
        counts.push(t.anchoring());
    }
    assert_eq!(counts, [0, 0, 0, 0, 1, 2, 3, 4, 5]);
}
