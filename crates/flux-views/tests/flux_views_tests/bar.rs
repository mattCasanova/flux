// The bar along the foot of a tab's row: how far a program there says its
// work has got.

use std::time::{Duration, Instant};

use flux_color::Color;
use flux_drawlist::{DrawList, Item};
use flux_math::Rect;
use flux_paneframe::{Progress, Stands};
use flux_views::{Bar, RowSays, Sidebar, SidebarForm};

use crate::rows::{drawn_at, full, tabs};

// The first row is 218 wide from 6 across and ends at 118 down: the bar is
// between its paddings, 2 thick and 3 above its foot.
const LINE: Rect = Rect::new(16.0, 113.0, 198.0, 2.0);
const CROSSING: Duration = Duration::from_millis(1400);

fn row(stands: Stands, done: Option<u8>, since: Option<Instant>) -> RowSays {
    RowSays {
        bar: Some(Bar {
            progress: Progress { stands, done },
            since,
        }),
        ..RowSays::default()
    }
}

// Each rect on the bar's line, the faint one it fills first.
fn on_the_line(list: &DrawList) -> Vec<(Rect, Color)> {
    let lies_there = |item: &Item| match item {
        Item::Rect { rect, color, .. }
            if rect.origin.y >= 112.0 && rect.bottom() <= 116.0 && rect.size.height <= 4.0 =>
        {
            Some((*rect, *color))
        }
        _ => None,
    };
    list.items().iter().filter_map(lies_there).collect()
}

fn drawn(
    says: RowSays,
    sidebar: &Sidebar,
    now: Instant,
) -> (Vec<(Rect, Color)>, Color, [Color; 2]) {
    let tabs = tabs([says]);
    let list = drawn_at(sidebar, 230.0, &tabs, now, None);
    let ui = &tabs.0.theme.ui;
    let others = [ui.sidebar_failed, ui.sidebar_bell];
    (on_the_line(&list), ui.sidebar_running, others)
}

fn filled(stands: Stands, done: Option<u8>) -> (Vec<(Rect, Color)>, Color, [Color; 2]) {
    drawn(row(stands, done, None), &full(), Instant::now())
}

fn faint(color: Color) -> Color {
    color.with_alpha(color.a * 0.18)
}

#[test]
fn a_row_whose_program_says_nothing_of_how_far_it_has_got_has_no_bar() {
    let (bars, ..) = drawn(RowSays::default(), &full(), Instant::now());
    assert_eq!(bars, []);
}

#[test]
fn the_bar_is_filled_as_far_as_the_work_has_got_on_a_faint_line_of_its_whole_length() {
    for (done, wide) in [
        (40, Some(79.0)),
        (0, None),
        (1, Some(2.0)),
        (100, Some(198.0)),
    ] {
        let (bars, running, _) = filled(Stands::Going, Some(done));
        let whole = (LINE, faint(running));
        let part = wide.map(|wide| (Rect::new(16.0, 113.0, wide, 2.0), running));
        let expected: Vec<(Rect, Color)> = [Some(whole), part].into_iter().flatten().collect();
        assert_eq!(bars, expected, "{done} of a hundred");
    }
}

#[test]
fn one_that_failed_is_in_the_failed_color_and_one_paused_in_the_bell_s_and_whole_with_no_percent() {
    let (failed, _, [red, _]) = filled(Stands::Failed, Some(50));
    assert_eq!(
        failed,
        [(LINE, faint(red)), (Rect::new(16.0, 113.0, 99.0, 2.0), red)]
    );
    let (paused, _, [_, yellow]) = filled(Stands::Paused, None);
    assert_eq!(paused, [(LINE, faint(yellow)), (LINE, yellow)]);
    let (failed_whole, ..) = filled(Stands::Failed, None);
    assert_eq!(failed_whole, [(LINE, faint(red)), (LINE, red)]);
}

// The head is the one disc: 4 across, and round.
fn head(bars: &[(Rect, Color)]) -> Option<f32> {
    let heads = bars.iter().filter(|(rect, _)| rect.size.height > 3.0);
    heads.map(|(rect, _)| rect.origin.x).next()
}

#[test]
fn one_at_work_with_no_percent_slides_across_from_when_its_command_began() {
    let began = Instant::now();
    let at = |share: f64| {
        let now = began + CROSSING.mul_f64(share);
        drawn(row(Stands::Going, None, Some(began)), &full(), now)
    };
    let (early, running, _) = at(0.35_f64);
    let (late, ..) = at(0.65_f64);
    let (early_head, late_head) = (head(&early), head(&late));
    assert!(
        early_head > Some(16.0) && early_head < late_head,
        "{early_head:?} then {late_head:?}"
    );
    assert!(late_head < Some(214.0));
    // The tail is behind the head, in the running color and fainter.
    let tail: Vec<&(Rect, Color)> = early
        .iter()
        .filter(|(rect, _)| rect.size.height <= 2.0)
        .collect();
    assert!(tail.len() > 2, "{tail:?}");
    for (piece, color) in tail {
        assert!(
            piece.right() <= early_head.unwrap_or(0.0) + 2.0 + 1e-3,
            "{piece:?}"
        );
        assert!(
            piece.origin.x >= 16.0 && piece.right() <= 214.0 + 1e-3,
            "{piece:?}"
        );
        assert_eq!(color.with_alpha(1.0), running.with_alpha(1.0));
        assert!(color.a <= running.a);
    }
    // A crossing later it is where it was, and so is one that has run for
    // days.
    let (again, ..) = at(1.35_f64);
    let (days_on, ..) = at(400_001.35_f64);
    assert_eq!(head(&again).map(f32::round), early_head.map(f32::round));
    assert_eq!(head(&days_on).map(f32::round), early_head.map(f32::round));
}

#[test]
fn what_slides_is_drawn_inside_the_line_s_room_and_starts_off_its_left_end() {
    let began = Instant::now();
    let tabs = tabs([row(Stands::Going, None, Some(began))]);
    let list = drawn_at(&full(), 230.0, &tabs, began, None);
    let room = Rect::new(16.0, 112.0, 198.0, 4.0);
    let clipped = list.clipped().filter(|(_, clip)| *clip == Some(room));
    let heads: Vec<f32> = clipped
        .filter_map(|(item, _)| match item {
            Item::Rect { rect, .. } => Some(rect.right()),
            _ => None,
        })
        .collect();
    assert_eq!(heads.len(), 1, "the head alone, and no tail yet");
    assert!(heads.iter().all(|right| *right <= 16.0), "{heads:?}");
    // One whose command has no moment yet is drawn as at its start.
    let unstamped = drawn(
        row(Stands::Going, None, None),
        &full(),
        began + CROSSING / 2,
    );
    assert_eq!(head(&unstamped.0), heads.first().map(|right| right - 4.0));
}

#[test]
fn where_the_sidebar_is_not_to_move_nothing_slides_and_what_is_filled_is_drawn() {
    let still = full().with_animate(false);
    let now = Instant::now();
    let (sliding, ..) = drawn(row(Stands::Going, None, Some(now)), &still, now);
    assert_eq!(sliding, []);
    let (bars, running, _) = drawn(row(Stands::Going, Some(40), None), &still, now);
    assert_eq!(
        bars.last(),
        Some(&(Rect::new(16.0, 113.0, 79.0, 2.0), running))
    );
}

#[test]
fn a_closed_rail_has_the_bar_under_its_icon() {
    let tabs = tabs([row(Stands::Going, Some(50), None)]);
    let rail = Sidebar::new(SidebarForm::Rail, 230.0);
    let list = drawn_at(&rail, 48.0, &tabs, Instant::now(), None);
    let running = tabs.0.theme.ui.sidebar_running;
    assert_eq!(
        on_the_line(&list),
        [
            (Rect::new(16.0, 113.0, 16.0, 2.0), faint(running)),
            (Rect::new(16.0, 113.0, 8.0, 2.0), running)
        ]
    );
}
