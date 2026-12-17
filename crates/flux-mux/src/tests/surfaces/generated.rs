//! A generated run of opens, splits, closes, exits, zooms, focus
//! moves, divider drags and saves over two tabs with surfaces. After
//! every step: the focus names a leaf its tab holds, zoom names the
//! focus or nothing, the leaves on screen lie inside the room and
//! apart, every tab holds a shell, no id is handed out twice, and the
//! shell in front is the one a model kept by the run names (`check`).
//! A drag and a save are judged as they are made (`held`). Nothing in
//! the run logs an error.

use std::collections::{HashMap, HashSet};

use flux_terminal::PaneId;
use flux_types::Rect;

use super::super::support::{Dice, mux_with_tabs, seed};
use super::{H, V};
use crate::{Leaf, MuxState, SplitAxis, Tab};
use held::Hold;

mod check;
mod held;

/// A room wide enough that five leaves, split a quarter off each way
/// along one line, all keep some room.
const ROOM: Rect = Rect::new(10.0, 20.0, 3000.0, 2000.0);

/// The most leaves the run lets a tab hold.
const MOST: usize = 5;

/// The rounding allowed, in pixels.
const SLACK: f32 = 0.01;

/// What the model keeps of a tab before a step: its shells in layout
/// order, the focused shell if a shell has the focus, and whether a
/// surface has it.
struct Before {
    shells: Vec<PaneId>,
    shell_focus: Option<PaneId>,
    on_surface: bool,
}

/// How often the run did what it must do to prove anything: each
/// counts a step whose result `check` or the step itself judged.
#[derive(Debug, Default)]
struct Counts {
    /// Checks of the shell in front with a surface in focus.
    over_surface: u32,
    /// Shells under a surface in focus that went while it kept the
    /// focus, their heir then checked as the shell in front.
    handed_on: u32,
    /// Shells split by `split_pane` under a zoomed surface, the zoom
    /// then seen to have ended.
    split_under_zoom: u32,
    /// Last shells beside a surface that closed or exited: the tab was
    /// reported empty and still held the shell.
    emptied: u32,
    /// Drags of a held divider that moved it.
    dragged: u32,
    /// Drags of a divider held beside a surface since closed: gone.
    gone_with_surface: u32,
    /// Saves written, read back and restored.
    saved: u32,
}

/// The run: the mux, its dice, every leaf id handed out, for each tab
/// (by its id) the shell the model says a surface in focus stands
/// over, and the divider held, if one is.
struct Run {
    mux: MuxState,
    dice: Dice,
    seen: HashSet<PaneId>,
    under: HashMap<u64, Option<PaneId>>,
    held: Option<Hold>,
    counts: Counts,
}

impl Run {
    /// Two tabs of one shell each, laid out over [`ROOM`].
    fn new(dice: u64) -> Self {
        let mut mux = mux_with_tabs(2);
        for tab in &mut mux.tabs {
            tab.layout(ROOM, 1.0);
        }
        let seen = mux.tabs.iter().flat_map(|tab| tab.root.ids()).collect();
        let under = mux.tabs.iter().map(|tab| (tab.id, None)).collect();
        Self {
            mux,
            dice: Dice(dice),
            seen,
            under,
            held: None,
            counts: Counts::default(),
        }
    }

    /// The tab in front.
    fn front(&self) -> &Tab {
        &self.mux.tabs[self.mux.current_tab]
    }

    /// A leaf id `new` just handed out: never one handed out before.
    fn fresh(&mut self, new: PaneId, what: &str) {
        assert!(
            self.seen.insert(new),
            "{what}: id {new} was handed out before"
        );
    }

    /// One of `ids` at random, or, one time in five, an id no leaf has.
    fn pick(&mut self, ids: &[PaneId]) -> PaneId {
        if ids.is_empty() || self.dice.below(5) == 0 {
            return 10_000 + u64::try_from(self.dice.below(10)).unwrap();
        }
        ids[self.dice.below(ids.len())]
    }

    /// A share for an opening, from a quarter to three quarters.
    fn share(&mut self) -> f32 {
        flux_types::num::f32_from_usize(25 + self.dice.below(51)) / 100.0
    }

    /// Side by side or stacked, at random.
    fn axis(&mut self) -> SplitAxis {
        if self.dice.below(2) == 0 { H } else { V }
    }
}

impl Run {
    /// Open a surface at the edge or beside a leaf of the tab in front.
    fn open(&mut self, beside: bool) -> &'static str {
        if self.front().root.leaves().len() >= MOST {
            return "open (full)";
        }
        let share = self.share();
        let opened = if beside {
            let leaves = self.front().root.leaf_ids();
            let target = self.pick(&leaves);
            self.mux.open_surface_beside(target, share)
        } else {
            self.mux.open_surface_at_edge(share)
        };
        if let Ok(id) = opened {
            self.fresh(id, "open");
        }
        "open"
    }

    /// Split the focused leaf, or a shell picked at random, of the tab
    /// in front; then lay the tabs out, as the app does.
    fn split(&mut self, focused: bool) -> &'static str {
        if self.front().root.leaves().len() >= MOST {
            return "split (full)";
        }
        let axis = self.axis();
        let split = if focused {
            self.mux.split_focused(axis, seed(0, 80, 24))
        } else {
            let zoomed_surface = self.front().is_zoomed() && self.front().focused_pane().is_none();
            let shells = self.front().root.ids();
            let target = self.pick(&shells);
            let split = self.mux.split_pane(target, axis, seed(0, 80, 24));
            if zoomed_surface && split.is_ok() {
                assert!(
                    !self.front().is_zoomed(),
                    "a split under a zoomed surface ends the zoom"
                );
                self.counts.split_under_zoom += 1;
            }
            split
        };
        if let Ok(id) = split {
            self.fresh(id, "split");
        }
        self.lay_out_all();
        "split"
    }

    /// Close a surface of the tab in front picked at random (or an id
    /// that is none), or the focused leaf.
    fn close(&mut self, focused: bool) -> &'static str {
        if !focused {
            let surfaces: Vec<PaneId> = self.front().surfaces().iter().map(|s| s.id()).collect();
            let target = self.pick(&surfaces);
            self.mux.close_surface(target);
            return "close a surface";
        }
        if self.mux.close_focused_pane() {
            let shell = self.front().focus;
            self.emptied(self.mux.current_tab, shell);
        }
        self.lay_out_all();
        "close the focused leaf"
    }

    /// A shell of any tab, picked at random, exits.
    fn exit(&mut self) -> &'static str {
        let shells: Vec<PaneId> = self
            .mux
            .tabs
            .iter()
            .flat_map(|tab| tab.root.ids())
            .collect();
        let shell = self.pick(&shells);
        if let Some(index) = self.mux.remove_pane_anywhere(shell) {
            self.emptied(index, shell);
        }
        self.lay_out_all();
        "exit"
    }

    /// Tab `index` was reported empty, its last shell `shell` closed or
    /// exited: it still holds that shell. The app closes the tab; were
    /// it the last, a new one opens.
    fn emptied(&mut self, index: usize, shell: PaneId) {
        let tab = &self.mux.tabs[index];
        assert_eq!(tab.root.ids(), vec![shell], "emptied");
        self.counts.emptied += u32::from(!tab.surfaces().is_empty());
        // True when no shell is left in any tab.
        if self.mux.close_tab(index) {
            let tab = self.mux.create_tab(seed(0, 80, 24)).unwrap();
            tab.layout(ROOM, 1.0);
            let new = tab.focus;
            self.fresh(new, "a new tab");
        }
    }

    /// Lay every tab out again in its room.
    fn lay_out_all(&mut self) {
        for tab in &mut self.mux.tabs {
            tab.layout(tab.content, 1.0);
        }
    }
}

impl Run {
    /// Zoom, a focus move, or another tab brought forward.
    fn look(&mut self, kind: usize) -> &'static str {
        match kind {
            0 => {
                let current = self.mux.current_tab;
                self.mux.tabs[current].toggle_zoom();
                "zoom"
            }
            1 => {
                let leaves = self.front().root.leaf_ids();
                let target = self.pick(&leaves);
                self.mux.focus_leaf(target);
                "focus a leaf"
            }
            2 => {
                let (along, by) = (self.dice.below(2), self.dice.step());
                let current = self.mux.current_tab;
                let (dx, dy) = if along == 0 { (by, 0) } else { (0, by) };
                self.mux.tabs[current].focus_direction(dx, dy);
                "move the focus"
            }
            _ => {
                let index = self.dice.below(self.mux.tabs.len());
                self.mux.select_tab(index);
                "bring a tab forward"
            }
        }
    }

    /// One step, picked at random.
    fn step(&mut self) -> &'static str {
        match self.dice.below(17) {
            0 | 1 => self.open(false),
            2 | 3 => self.open(true),
            4 => self.split(true),
            5 => self.split(false),
            6 => self.close(false),
            7 => self.close(true),
            8 => self.exit(),
            13 => self.press(),
            14 | 15 => self.drag(),
            16 => self.save(),
            kind => self.look(kind - 9),
        }
    }

    /// What the model keeps of every tab before a step.
    fn before(&self) -> HashMap<u64, Before> {
        let keep = |tab: &Tab| Before {
            shells: tab.root.ids(),
            shell_focus: tab.focused_pane().map(|pane| pane.id),
            on_surface: matches!(tab.focused_leaf(), Some(Leaf::Surface(_))),
        };
        self.mux
            .tabs
            .iter()
            .map(|tab| (tab.id, keep(tab)))
            .collect()
    }

    /// Bring the model up to date after a step: the shell under the
    /// surfaces goes to its heir when it goes (the next shell in layout
    /// order, else the one before), and is the focused shell when a
    /// surface takes the focus from it.
    fn follow(&mut self, before: &HashMap<u64, Before>) {
        for tab in &self.mux.tabs {
            let under = self.under.entry(tab.id).or_insert(None);
            let Some(was) = before.get(&tab.id) else {
                continue;
            };
            let shells = tab.root.ids();
            let on_surface = matches!(tab.focused_leaf(), Some(Leaf::Surface(_)));
            let gone = was.shells.iter().position(|id| !shells.contains(id));
            if let Some(at) = gone.filter(|at| *under == was.shells.get(*at).copied()) {
                let next = was.shells.get(at + 1);
                *under = next.or_else(|| was.shells.get(at.checked_sub(1)?)).copied();
                // Judged by `check` only while a surface has the focus.
                self.counts.handed_on += u32::from(was.on_surface && on_surface);
            }
            if on_surface && was.shell_focus.is_some() {
                *under = was.shell_focus;
            }
        }
        let open: HashSet<u64> = self.mux.tabs.iter().map(|tab| tab.id).collect();
        self.under.retain(|id, _| open.contains(id));
    }
}

/// Twenty runs of five hundred steps. The run is held to floors of
/// what it must have done, so it cannot pass by doing nothing: each
/// counts a step that was judged (see [`Counts`]).
#[test]
fn every_step_keeps_the_tabs_whole_and_the_shell_in_front_known() {
    let mut counts = Counts::default();
    for seed in 1..=20_u64 {
        let ((), log) = flux_testlog::logged(|| {
            let mut run = Run::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            for n in 0..500 {
                let before = run.before();
                let what = run.step();
                run.follow(&before);
                run.check(n, what);
            }
            counts.add(&run.counts);
        });
        let errors = flux_testlog::at(&log, log::Level::Error);
        assert!(errors.is_empty(), "seed {seed}: {errors:?}");
    }
    assert!(counts.over_floors(), "{counts:?}");
}
