//! The tab on screen moved one place up or down the list. Inside its
//! group it changes places with its neighbour; at its group's edge the
//! list stays as it is and the tab joins the group beside it; at the
//! list's ends, or with a page in front, nothing happens.

use std::ops::Range;

use flux_testlog::{at, logged};
use log::Level;

use super::super::support::{Dice, mux_with_tabs};
use super::{grouped, on_screen, shape};
use crate::{MuxState, Page};

/// The ids of the tabs, in the list's order.
fn ids(mux: &MuxState) -> Vec<u64> {
    mux.tabs.iter().map(|tab| tab.id).collect()
}

/// A group as the rule reads it: its name, its tabs' ids, its front's.
type Plain = (Option<String>, Vec<u64>, u64);

fn plain(mux: &MuxState) -> Vec<Plain> {
    let names = mux.groups().into_iter().map(|g| g.name.map(str::to_owned));
    let shapes = shape(mux).into_iter();
    names
        .zip(shapes)
        .map(|(n, (ids, front))| (n, ids, front))
        .collect()
}

/// All a step may change: each group's name, places and front, the
/// ids in order, the tab on screen, and the shell a page in front
/// goes back to.
type Whole = (
    Vec<(Option<String>, Range<usize>, usize)>,
    Vec<u64>,
    usize,
    Option<usize>,
);

fn whole(mux: &MuxState) -> Whole {
    let views = mux.groups().into_iter();
    let groups = views.map(|g| (g.name.map(str::to_owned), g.tabs, g.front));
    (
        groups.collect(),
        ids(mux),
        mux.current_tab,
        mux.shell_behind(),
    )
}

/// Inside a group of three, the middle tab goes up, down twice and up:
/// it changes places with each neighbour and stays on screen, and no
/// count or front changes, its own group's or the others'.
#[test]
fn inside_its_group_a_tab_changes_places_with_its_neighbour() {
    let mut mux = grouped(&[1, 3, 1]);
    assert!(mux.select_tab(2));
    let fronts = [0, 2, 4];
    let mut seen = Vec::new();
    for step in [-1, 1, 1, -1] {
        assert!(mux.step_tab(step), "{step} after {seen:?}");
        assert_eq!(on_screen(&mux), 2);
        let groups = shape(&mux);
        let made: Vec<u64> = groups.iter().map(|(_, front)| *front).collect();
        assert_eq!(made, fronts);
        seen.push((groups[1].0.clone(), mux.current_tab));
    }
    let order = |ids: [u64; 3], at| (ids.to_vec(), at);
    let want = [
        order([2, 1, 3], 1),
        order([1, 2, 3], 2),
        order([1, 3, 2], 3),
        order([1, 2, 3], 2),
    ];
    assert_eq!(seen, want);
    assert_eq!(ids(&mux), [0, 1, 2, 3, 4]);
}

/// Groups [0 1] [2 3 4] [5]: tab `id` on screen, with tab `other`
/// shown before it, so that the group it joins has another front.
fn hop_from(id: u64, other: u64, step: i32) -> MuxState {
    let mut mux = grouped(&[2, 3, 1]);
    mux.select_tab(usize::try_from(other).unwrap());
    mux.select_tab(usize::try_from(id).unwrap());
    let at = mux.current_tab;
    assert!(mux.step_tab(step), "tab {id} by {step}");
    assert_eq!((on_screen(&mux), mux.current_tab), (id, at));
    assert_eq!(ids(&mux), [0, 1, 2, 3, 4, 5], "the list did not change");
    mux.check_groups().unwrap();
    mux
}

/// From each group's edge, the tab joins the group beside it, as its
/// front, and that group opens. The group it left keeps in front the
/// tab now at its near edge: its new first going up, its new last
/// going down. The tab on screen is always its group's front (the
/// check holds it so), so the group it leaves never keeps its front.
#[test]
fn at_its_groups_edge_a_tab_joins_the_group_beside_it() {
    let mux = hop_from(1, 3, 1);
    assert_eq!(
        shape(&mux),
        [(vec![0], 0), (vec![1, 2, 3, 4], 1), (vec![5], 5)]
    );
    assert_eq!(mux.open_group(), Some(1));

    let mux = hop_from(2, 0, -1);
    assert_eq!(
        shape(&mux),
        [(vec![0, 1, 2], 2), (vec![3, 4], 3), (vec![5], 5)]
    );
    assert_eq!(mux.open_group(), Some(0));

    let mux = hop_from(4, 5, 1);
    assert_eq!(
        shape(&mux),
        [(vec![0, 1], 1), (vec![2, 3], 3), (vec![4, 5], 4)]
    );
    assert_eq!(mux.open_group(), Some(2));

    // The last group's only tab: its group goes.
    let mux = hop_from(5, 3, -1);
    assert_eq!(shape(&mux), [(vec![0, 1], 1), (vec![2, 3, 4, 5], 5)]);
    assert_eq!(mux.open_group(), Some(1));
}

/// Groups "a" [0 1], "b" [2], "c" [3 4], tab 2 on screen.
fn lone_in_the_middle() -> MuxState {
    let mut mux = grouped(&[2, 1, 2]);
    for (k, name) in ["a", "b", "c"].into_iter().enumerate() {
        assert!(mux.name_group(k, Some(name.into())));
    }
    assert!(mux.select_tab(2));
    mux
}

/// The middle group's only tab joins the group above, or, afresh, the
/// group below: its group goes, and the others keep their names.
#[test]
fn a_groups_only_tab_takes_its_group_with_it() {
    let names = |mux: &MuxState| {
        let groups = mux.groups().into_iter();
        groups
            .map(|g| g.name.map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let kept = [Some("a".to_owned()), Some("c".to_owned())];

    let mut mux = lone_in_the_middle();
    assert!(mux.step_tab(-1));
    assert_eq!(shape(&mux), [(vec![0, 1, 2], 2), (vec![3, 4], 4)]);
    assert_eq!((names(&mux), mux.open_group()), (kept.to_vec(), Some(0)));

    // Its group gone, a step back takes it on into the group beside.
    assert!(mux.step_tab(1));
    assert_eq!(shape(&mux), [(vec![0, 1], 1), (vec![2, 3, 4], 2)]);

    let mut mux = lone_in_the_middle();
    assert!(mux.step_tab(1));
    assert_eq!(shape(&mux), [(vec![0, 1], 1), (vec![2, 3, 4], 2)]);
    assert_eq!((names(&mux), mux.open_group()), (kept.to_vec(), Some(1)));
    assert_eq!(mux.current_tab, 2);
}

/// `step` refused on `mux`: false, and nothing changed.
fn refused(mux: &mut MuxState, step: i32, why: &str) {
    let before = whole(mux);
    assert!(!mux.step_tab(step), "{why}");
    assert_eq!(whole(mux), before, "{why}");
}

/// Past either end of the list, with a page in front, and with no tab
/// there is nowhere to go. A step other than one up or down is a bug
/// in the caller: refused, and said.
#[test]
fn a_step_with_nowhere_to_go_changes_nothing() {
    let mut mux = grouped(&[2, 3, 1]);
    mux.name_group(1, Some("web".into()));
    mux.select_tab(0);
    refused(&mut mux, -1, "the first tab, up");
    mux.select_tab(5);
    refused(&mut mux, 1, "the last tab, down");

    let mut one = grouped(&[3]);
    refused(&mut one, 1, "one group: its last tab, down");
    one.select_tab(0);
    refused(&mut one, -1, "one group: its first tab, up");

    // The page sits after the last shell; down from that shell is the
    // list's end still, and with the page in front nothing moves, nor
    // is the shell it goes back to forgotten (the second, where the
    // last is what a page with none remembered goes back to). None of
    // it is a bug, so none of it is said.
    let mut mux = grouped(&[2, 2]);
    mux.select_tab(1);
    mux.open_page(Page::Settings);
    assert_eq!(mux.shell_behind(), Some(1));
    let ((), log) = logged(|| {
        refused(&mut mux, 1, "the page in front, down");
        refused(&mut mux, -1, "the page in front, up");
        mux.select_tab(3);
        refused(&mut mux, 1, "the last shell, down to the page");
        refused(&mut mux_with_tabs(0), 1, "no tab");
    });
    assert!(at(&log, Level::Error).is_empty(), "{log:?}");

    for step in [0, 2, -2] {
        let mut mux = grouped(&[2, 2]);
        let ((), log) = logged(|| refused(&mut mux, step, "a step of more than one"));
        let said = format!("a tab was to move {step} places; it moves one, up or down");
        assert_eq!(at(&log, Level::Error), [said.as_str()]);
    }
}

/// A shell the groups do not cover is a bug elsewhere: a step from it
/// is refused, and said each time.
#[test]
fn a_step_from_a_shell_in_no_group_is_refused_and_said() {
    // The second shell and the page change places, the counts as they
    // were: the page stands in the group's slots, the shell past them.
    let mut mux = grouped(&[2]);
    mux.select_tab(1);
    mux.open_page(Page::Settings);
    mux.tabs.swap(1, 2);
    mux.current_tab = 2;
    let said = format!(
        "shell tab {} is in no group; it does not move",
        mux.tabs[2].id
    );
    for step in [-1, 1] {
        let before = whole(&mux);
        let (moved, log) = logged(|| mux.step_tab(step));
        assert!(!moved, "{step}");
        assert_eq!(whole(&mux), before, "{step}");
        assert_eq!(at(&log, Level::Error), [said.as_str()], "{step}");
    }
}

/// Down then up, and up then down, from every place of "a" [0 1],
/// "web" [2 3 4], [5]: the list and the groups are as they were, with
/// two exceptions, each the rule at work. A step past an end is
/// refused, and tested above.
#[test]
fn a_step_and_its_opposite_come_back() {
    let (a, web) = (Some("a".to_owned()), Some("web".to_owned()));
    for place in 0..6 {
        for (there, back) in [(1, -1), (-1, 1)] {
            let mut mux = grouped(&[2, 3, 1]);
            mux.name_group(0, a.clone());
            mux.name_group(1, web.clone());
            mux.select_tab(place);
            let before = plain(&mux);
            if !mux.step_tab(there) {
                continue;
            }
            let came_back = mux.step_tab(back);
            let (after, why) = (plain(&mux), format!("{place} by {there}, then back"));
            match (place, there) {
                // Tab 1 passed through "web", which now has its near
                // edge, 2, in front, where it had 4.
                (1, 1) => {
                    assert!(came_back, "{why}");
                    let web = (web.clone(), vec![2, 3, 4], 2);
                    assert_eq!(after, [(a.clone(), vec![0, 1], 1), web, (None, vec![5], 5)]);
                }
                // Tab 5, alone in the last group, took its group with
                // it: below "web" there is no group left to go back to.
                (5, -1) => {
                    assert!(!came_back, "{why}");
                    let web = (web.clone(), vec![2, 3, 4, 5], 5);
                    assert_eq!(after, [(a.clone(), vec![0, 1], 1), web]);
                }
                _ => {
                    assert!(came_back, "{why}");
                    assert_eq!(after, before, "{why}");
                }
            }
            assert_eq!(on_screen(&mux), u64::try_from(place).unwrap(), "{why}");
        }
    }
}

/// After a hop and a move inside the group, the session file brings
/// back the same groups, the tab in front, and the moved tab where it
/// now stands.
#[test]
fn the_file_written_after_a_step_reads_back_the_same() {
    let mut mux = grouped(&[2, 3, 1]);
    mux.name_group(0, Some("web".into()));
    assert!(mux.select_tab(2));
    assert!(mux.name_tab(2, Some("moved".into())));
    assert!(mux.step_tab(-1), "into group 0");
    assert!(mux.step_tab(-1), "inside group 0");
    assert_eq!(shape(&mux)[..2], [(vec![0, 2, 1], 2), (vec![3, 4], 3)]);

    let (text, back) = super::file::through_the_file(&mux);
    assert_eq!(back.groups(), mux.groups(), "{text}");
    assert_eq!(back.current_tab, 1, "{text}");
    assert_eq!(back.tabs[1].name.as_deref(), Some("moved"), "{text}");
}

/// The rule, written over plain groups: what a step of tab `id` (`up`
/// or down) makes of `groups`; `None` where it does nothing.
fn by_the_rule(groups: &[Plain], id: u64, up: bool) -> Option<Vec<Plain>> {
    let mut groups = groups.to_vec();
    let g = groups.iter().position(|(_, ids, _)| ids.contains(&id))?;
    let at = groups[g].1.iter().position(|tab| *tab == id)?;
    let last = groups[g].1.len() - 1;
    match (up, at) {
        (true, 1..) => groups[g].1.swap(at, at - 1),
        (false, _) if at < last => groups[g].1.swap(at, at + 1),
        _ => {
            let to = if up { g.checked_sub(1)? } else { g + 1 };
            groups.get(to)?;
            let left = &mut groups[g].1;
            left.remove(at);
            let edge = if up { left.first() } else { left.last() };
            if let Some(&edge) = edge
                && groups[g].2 == id
            {
                groups[g].2 = edge;
            }
            let joined = &mut groups[to];
            joined.1.insert(if up { joined.1.len() } else { 0 }, id);
            joined.2 = id;
            groups.retain(|(_, ids, _)| !ids.is_empty());
        }
    }
    Some(groups)
}

/// How many steps of each kind the generated runs took.
#[derive(Debug, Default)]
struct Took {
    inside: usize,
    hops: usize,
    groups_gone: usize,
    refused: usize,
}

/// One generated mux: up to four groups of up to three tabs, some
/// named, the page open now and then, any tab in front.
fn generated(dice: &mut Dice) -> MuxState {
    let groups = 1 + dice.below(4);
    let sizes: Vec<usize> = (0..groups).map(|_| 1 + dice.below(3)).collect();
    let mut mux = grouped(&sizes);
    for k in 0..groups {
        if dice.below(2) == 0 {
            mux.name_group(k, Some(format!("g{k}")));
        }
    }
    if dice.below(4) == 0 {
        mux.open_page(Page::Settings);
    }
    mux.select_tab(dice.below(mux.tabs.len()));
    mux
}

/// On generated groups, every step does what the rule says, written
/// out again over lists of ids, and the check holds after it.
#[test]
fn every_generated_step_is_the_rule() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    let mut took = Took::default();
    for run in 0..300 {
        let mut mux = generated(&mut dice);
        for step in 0..12 {
            let up = dice.below(2) == 0;
            let (before, shown) = (plain(&mux), mux.focused_tab().unwrap().id);
            let page = mux.focused_tab().unwrap().page().is_some();
            let want = if page {
                None
            } else {
                by_the_rule(&before, shown, up)
            };
            let moved = mux.step_tab(if up { -1 } else { 1 });
            let why = format!("run {run}, step {step}, tab {shown}, up {up}: {before:?}");
            assert_eq!(moved, want.is_some(), "{why}");
            assert_eq!(plain(&mux), want.unwrap_or_else(|| before.clone()), "{why}");
            assert_eq!(mux.focused_tab().unwrap().id, shown, "{why}");
            mux.check_groups().unwrap();
            let after = plain(&mux);
            let counts = |groups: &[Plain]| groups.iter().map(|g| g.1.len()).collect::<Vec<_>>();
            let hop = moved && counts(&after) != counts(&before);
            took.refused += usize::from(!moved);
            took.groups_gone += usize::from(after.len() < before.len());
            took.hops += usize::from(hop);
            took.inside += usize::from(moved && !hop);
        }
    }
    // About half of what this seed gives.
    let floors = [
        (took.inside, 900),
        (took.hops, 300),
        (took.groups_gone, 25),
        (took.refused, 500),
    ];
    for (taken, floor) in floors {
        assert!(taken >= floor, "{taken} under {floor}: {took:?}");
    }
}
