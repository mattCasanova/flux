//! A generated run of opens, splits, closes, exits, zooms and focus
//! moves over two tabs with surfaces. After every step: the focus
//! names a leaf its tab holds, zoom names the focus or nothing, the
//! leaves on screen lie inside the room and apart, every tab holds a
//! shell, no id is handed out twice, and the shell in front is the one
//! a model kept by the run names. Nothing in the run logs an error.

use std::collections::{HashMap, HashSet};

use flux_terminal::PaneId;
use flux_types::Rect;

use super::super::support::{Dice, mux_with_tabs, seed};
use super::{H, V};
use crate::{Leaf, MuxState, SplitAxis, Tab};

/// A room wide enough that five leaves, split a quarter off each way
/// along one line, all keep some room.
const ROOM: Rect = Rect::new(10.0, 20.0, 3000.0, 2000.0);

/// The most leaves the run lets a tab hold.
const MOST: usize = 5;

/// The rounding allowed, in pixels.
const SLACK: f32 = 0.01;

/// What the model keeps of a tab before a step: its shells in layout
/// order, and the focused shell, if a shell has the focus.
struct Before {
    shells: Vec<PaneId>,
    shell_focus: Option<PaneId>,
}

/// How often the run did what it must do to prove anything.
#[derive(Debug, Default)]
struct Counts {
    /// Checks of the shell in front with a surface in focus.
    over_surface: u32,
    /// Times the shell under the surfaces went and its heir took over.
    handed_on: u32,
    /// Shells split by `split_pane` under a zoomed surface.
    split_under_zoom: u32,
    /// Tabs closed after their last shell closed or exited.
    emptied: u32,
}

/// The run: the mux, its dice, every leaf id handed out, and for each
/// tab (by its id) the shell the model says a surface in focus stands
/// over.
struct Run {
    mux: MuxState,
    dice: Dice,
    seen: HashSet<PaneId>,
    under: HashMap<u64, Option<PaneId>>,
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
            self.counts.split_under_zoom += u32::from(zoomed_surface && split.is_ok());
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
        assert_eq!(self.mux.tabs[index].root.ids(), vec![shell], "emptied");
        self.counts.emptied += 1;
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
        match self.dice.below(13) {
            0 | 1 => self.open(false),
            2 | 3 => self.open(true),
            4 => self.split(true),
            5 => self.split(false),
            6 => self.close(false),
            7 => self.close(true),
            8 => self.exit(),
            kind => self.look(kind - 9),
        }
    }

    /// What the model keeps of every tab before a step.
    fn before(&self) -> HashMap<u64, Before> {
        let keep = |tab: &Tab| Before {
            shells: tab.root.ids(),
            shell_focus: tab.focused_pane().map(|pane| pane.id),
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
            let gone = was.shells.iter().position(|id| !shells.contains(id));
            if let Some(at) = gone.filter(|at| *under == was.shells.get(*at).copied()) {
                let next = was.shells.get(at + 1);
                *under = next.or_else(|| was.shells.get(at.checked_sub(1)?)).copied();
                self.counts.handed_on += 1;
            }
            if matches!(tab.focused_leaf(), Some(Leaf::Surface(_))) && was.shell_focus.is_some() {
                *under = was.shell_focus;
            }
        }
        let open: HashSet<u64> = self.mux.tabs.iter().map(|tab| tab.id).collect();
        self.under.retain(|id, _| open.contains(id));
    }
}

/// Whether `a` and `b` share no pixel.
fn apart(a: Rect, b: Rect) -> bool {
    a.x + a.width <= b.x + SLACK
        || b.x + b.width <= a.x + SLACK
        || a.y + a.height <= b.y + SLACK
        || b.y + b.height <= a.y + SLACK
}

/// Whether `r` lies inside `room`.
fn inside(r: Rect, room: Rect) -> bool {
    r.x >= room.x - SLACK
        && r.y >= room.y - SLACK
        && r.x + r.width <= room.x + room.width + SLACK
        && r.y + r.height <= room.y + room.height + SLACK
}

impl Run {
    /// What must hold of every tab after step `n`, `what`.
    fn check(&mut self, n: usize, what: &str) {
        let mut ids = HashSet::new();
        for tab in &self.mux.tabs {
            let at = format!("step {n} ({what}), tab {}", tab.id);
            assert!(tab.root.holds(tab.focus), "{at}: the focus is no leaf");
            let zoom = tab.zoomed;
            assert!(zoom.is_none() || zoom == Some(tab.focus), "{at}: {zoom:?}");
            assert!(!tab.root.ids().is_empty(), "{at}: no shell");
            let want = match tab.focused_leaf() {
                Some(Leaf::Surface(_)) => {
                    self.counts.over_surface += 1;
                    self.under.get(&tab.id).copied().flatten()
                }
                Some(Leaf::Shell(_)) | None => Some(tab.focus),
            };
            assert_eq!(tab.shell_in_front().map(|pane| pane.id), want, "{at}");
            let rects: Vec<Rect> = tab.visible_leaves().iter().map(Leaf::viewport).collect();
            assert!(
                rects.iter().all(|r| inside(*r, tab.content)),
                "{at}: {rects:?}"
            );
            for (i, a) in rects.iter().enumerate() {
                assert!(
                    rects[i + 1..].iter().all(|b| apart(*a, *b)),
                    "{at}: {rects:?}"
                );
            }
            assert!(
                !tab.is_zoomed() || rects == [tab.content],
                "{at}: {rects:?}"
            );
            for id in tab.root.leaf_ids() {
                assert!(self.seen.contains(&id) && ids.insert(id), "{at}: id {id}");
            }
        }
    }
}

/// Twenty runs of five hundred steps. The run is held to floors of
/// what it must have done, so it cannot pass by doing nothing: checks
/// with a surface in focus, heirs, splits under a zoomed surface, and
/// tabs emptied.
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
            counts.over_surface += run.counts.over_surface;
            counts.handed_on += run.counts.handed_on;
            counts.split_under_zoom += run.counts.split_under_zoom;
            counts.emptied += run.counts.emptied;
        });
        let errors = flux_testlog::at(&log, log::Level::Error);
        assert!(errors.is_empty(), "seed {seed}: {errors:?}");
    }
    assert!(
        counts.over_surface > 3_000
            && counts.handed_on > 100
            && counts.split_under_zoom > 10
            && counts.emptied > 200,
        "{counts:?}"
    );
}
