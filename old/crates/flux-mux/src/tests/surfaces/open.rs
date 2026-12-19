//! Opening a surface at the edge of the tab in front or beside one of
//! its leaves: where it goes, what it takes from whom, that it ends
//! zoom, and that every refusal changes nothing.

use anyhow::Result;
use flux_terminal::PaneId;
use flux_types::Rect;

use super::super::dividers::{Splits, ratios};
use super::super::support::mux_with_tabs;
use super::{H, ROOM, V, placed, rect_of, shells, surface_focused};
use crate::layout::RATIO_RANGE;
use crate::{MuxState, Page};

/// The bits of each ratio of `mux`'s first tab, the root's first.
fn ratio_bits(mux: &MuxState) -> Vec<u32> {
    ratios(&mux.tabs[0].root)
        .iter()
        .map(|r| r.to_bits())
        .collect()
}

/// The shells keep their tree and its ratios, and share the left 450
/// pixels as they shared the whole; the surface has the right 150 of
/// the 600 past the root's gap, to the pixel. In a tab of one shell
/// and of three split both ways. The surface takes the next id and
/// the focus.
#[test]
fn a_surface_at_the_edge_takes_the_right_of_the_whole_tab() {
    let left = Rect::new(10.0, 20.0, 450.0, 414.0);
    let cases: [&Splits; 3] = [&[], &[(0, H), (1, V)], &[(0, V), (1, H)]];
    for splits in cases {
        let (mut mux, ids) = shells(splits);
        let mut before = vec![0.75_f32.to_bits()];
        before.extend(ratio_bits(&mux));
        mux.tabs[0].layout(left, 1.0);
        let mut want = placed(&mux.tabs[0]);
        mux.tabs[0].layout(ROOM, 1.0);
        let next = mux.next_pane_id;
        let id = mux.open_surface_at_edge(0.25).unwrap();
        want.push((id, Rect::new(474.0, 20.0, 150.0, 414.0)));
        let tab = &mux.tabs[0];
        assert_eq!(placed(tab), want, "{splits:?}");
        assert_eq!(ratio_bits(&mux), before, "{splits:?}");
        assert_eq!((id, mux.next_pane_id), (next, next + 1));
        assert!(surface_focused(tab, id) && tab.focused_pane().is_none());
        assert_eq!(tab.root.ids(), ids, "the shells are the same shells");
    }
}

/// Beside the second of three shells (A | B / C) with a share of 0.3:
/// B's old rect now holds B and, right of it past a gap, the surface
/// with 0.3 of what is past the gap; A and C have not moved.
#[test]
fn a_surface_beside_a_shell_shares_that_shells_room_alone() {
    let (mut mux, ids) = shells(&[(0, H), (1, V)]);
    let [a, b, c] = ids[..] else {
        panic!("three shells: {ids:?}")
    };
    let (was_a, was_b, was_c) = (
        rect_of(&mux.tabs[0], a),
        rect_of(&mux.tabs[0], b),
        rect_of(&mux.tabs[0], c),
    );
    let id = mux.open_surface_beside(b, 0.3).unwrap();
    let tab = &mux.tabs[0];
    assert_eq!(tab.root.leaf_ids(), vec![a, b, id, c]);
    assert_eq!((rect_of(tab, a), rect_of(tab, c)), (was_a, was_c));
    let past_gap = was_b.width - 14.0;
    let kept = past_gap * (1.0 - 0.3);
    let (shell, surface) = (rect_of(tab, b), rect_of(tab, id));
    assert_eq!(
        (shell, surface),
        (
            Rect::new(was_b.x, was_b.y, kept, was_b.height),
            Rect::new(
                was_b.x + kept + 14.0,
                was_b.y,
                was_b.width - kept - 14.0,
                was_b.height
            ),
        )
    );
    let share = surface.width / past_gap;
    assert!((share - 0.3).abs() < 1e-5, "{share}");
    assert!(surface_focused(tab, id));
}

/// What a refusal must leave as it was: the tab in front's leaves,
/// focus, zoom and shell under the surfaces; and the next id.
type Kept = (Option<(Vec<PaneId>, PaneId, bool, Option<PaneId>)>, PaneId);

fn kept(mux: &MuxState) -> Kept {
    let tab = mux.focused_tab().map(|tab| {
        (
            tab.root.leaf_ids(),
            tab.focus,
            tab.is_zoomed(),
            tab.shell_under,
        )
    });
    (tab, mux.next_pane_id)
}

/// Each way to open a surface, given the shell to open it beside.
type Open = fn(&mut MuxState, PaneId) -> Result<PaneId>;
const OPENS: [Open; 2] = [
    |mux, _| mux.open_surface_at_edge(0.25),
    |mux, beside| mux.open_surface_beside(beside, 0.25),
];

/// Both openings end zoom, and lay every leaf out again: what each
/// leaf has after the open is what a fresh layout gives it.
#[test]
fn an_opening_ends_zoom_and_lays_the_tab_out_again() {
    for open in OPENS {
        let (mut mux, ids) = shells(&[(0, H), (1, V)]);
        assert!(mux.tabs[0].toggle_zoom());
        let id = open(&mut mux, ids[1]).unwrap();
        let tab = &mut mux.tabs[0];
        assert!(!tab.is_zoomed() && surface_focused(tab, id));
        let after = placed(tab);
        tab.layout(ROOM, 1.0);
        assert_eq!(after, placed(tab));
    }
}

/// Refused, changing nothing and logging no error: no tab at all, a
/// page in front, a target the tab in front does not hold (999, or a
/// shell of another tab), and a share of 0, 1, more than 1, less than
/// 0 or not a number. A zoom in force stays.
#[test]
fn a_refused_opening_changes_nothing() {
    let mut none = MuxState::new();
    let mut page = mux_with_tabs(1);
    page.open_page(Page::Settings);
    for mux in [&mut none, &mut page] {
        let was = kept(mux);
        for open in OPENS {
            open(mux, 0).unwrap_err();
        }
        assert_eq!(kept(mux), was);
    }
    let mut mux = mux_with_tabs(2);
    let elsewhere = mux.tabs[0].focus;
    let ours = mux.tabs[1].focus;
    mux.split_focused(H, super::super::support::seed(0, 40, 24))
        .unwrap();
    assert!(mux.tabs[1].toggle_zoom());
    let was = kept(&mux);
    let ((), log) = flux_testlog::logged(|| {
        for target in [999, elsewhere] {
            mux.open_surface_beside(target, 0.25).unwrap_err();
        }
        for share in [0.0, 1.0, 2.0, -0.5, f32::NAN] {
            let error = mux.open_surface_at_edge(share).unwrap_err();
            assert!(error.to_string().contains("between 0 and 1"), "{error}");
            mux.open_surface_beside(ours, share).unwrap_err();
        }
    });
    assert_eq!(kept(&mux), was);
    assert!(
        flux_testlog::at(&log, log::Level::Error).is_empty(),
        "{log:?}"
    );
}

/// A share past what `RATIO_RANGE` allows is held to it, not refused:
/// 0.01 gives the surface 0.05 of the room, 0.99 gives it 0.95. At
/// the edge it is the root's ratio; beside the second of two shells,
/// the new split's, the root's left at a half.
#[test]
fn a_share_past_the_ratios_range_is_held_to_it() {
    let half = 0.5_f32.to_bits();
    for (share, ratio) in [(0.01, RATIO_RANGE.end()), (0.99, RATIO_RANGE.start())] {
        let (mut mux, _) = shells(&[]);
        mux.open_surface_at_edge(share).unwrap();
        assert_eq!(ratio_bits(&mux), [ratio.to_bits()], "at the edge, {share}");
        let (mut mux, ids) = shells(&[(0, H)]);
        mux.open_surface_beside(ids[1], share).unwrap();
        assert_eq!(ratio_bits(&mux), [half, ratio.to_bits()], "beside, {share}");
    }
}
