use std::mem;

use flux_drawlist::{DrawList, Item, Part, Run};
use flux_math::{Rect, Scale};

// What was made of each run of the last list drawn, so that a frame in
// which one part of the window changed makes that part again and no
// other: a bar that slid, a caret that blinked, a key typed (Matt,
// 2026-12-31). Each frame makes the whole window from data, so most of a
// list is the list before it.
//
// A run stands only while its items and their clips are, field for
// field, what they were. Nothing has to say that a part changed, and
// nothing can forget to: what was handed over is compared. `M` is what
// is made of a run: on the GPU, its quads in a buffer.
#[derive(Debug)]
pub(crate) struct Kept<M> {
    runs: Vec<KeptRun<M>>,
    // What the runs were made for. For anything else none stands.
    made_for: Option<MadeFor>,
}

// What a run's quads depend on that is not in its items: where a point
// falls in pixels, and where a pixel falls in the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MadeFor {
    pub(crate) scale: Scale,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

#[derive(Debug)]
struct KeptRun<M> {
    key: Key,
    items: Vec<Item>,
    clips: Vec<Option<Rect>>,
    made: M,
}

// A part by its name, and what lies between two parts by its place among
// the like in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Named(Part),
    Between(usize),
}

impl<M> Kept<M> {
    pub(crate) const fn new() -> Self {
        Self {
            runs: Vec::new(),
            made_for: None,
        }
    }

    // Something the quads were made from is not what it was (a font, a
    // weight): every run is made again at the next list.
    pub(crate) fn forget(&mut self) {
        self.runs.clear();
    }

    // The list's runs, each as it was kept where it is what it was, and
    // made by `make` where it is not. `make` is handed what the run of
    // that name was made into before, to use again if it can. A run the
    // list no longer has is let go.
    pub(crate) fn take<F>(&mut self, list: DrawList, made_for: MadeFor, mut make: F)
    where
        F: FnMut(&Run, Option<M>) -> M,
    {
        if self.made_for != Some(made_for) {
            self.runs.clear();
            self.made_for = Some(made_for);
        }
        let mut was = mem::take(&mut self.runs);
        let mut between = 0;
        for run in list.into_runs() {
            let key = run.part.map_or_else(
                || {
                    between += 1;
                    Key::Between(between)
                },
                Key::Named,
            );
            // Two runs of one name: the second finds nothing kept, and is
            // made again each frame. Right, and slower than it need be.
            let before = was
                .iter()
                .position(|kept| kept.key == key)
                .map(|at| was.swap_remove(at));
            let kept = match before {
                Some(same) if same.items == run.items && same.clips == run.clips => same,
                other => KeptRun {
                    key,
                    made: make(&run, other.map(|changed| changed.made)),
                    items: run.items,
                    clips: run.clips,
                },
            };
            self.runs.push(kept);
        }
    }

    // What each run was made into, in the list's order.
    pub(crate) fn made(&self) -> impl Iterator<Item = &M> {
        self.runs.iter().map(|run| &run.made)
    }
}

#[cfg(test)]
mod tests {
    use flux_color::Color;
    use flux_drawlist::{DrawList, Part};
    use flux_math::{Rect, Scale};

    use super::{Kept, MadeFor};

    const AT: MadeFor = MadeFor {
        scale: Scale(2.0),
        width: 800,
        height: 600,
    };
    const SPOT: Rect = Rect::new(0.0, 0.0, 10.0, 10.0);
    const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);

    // A window of a ground, a pane's output and a sidebar whose bar is
    // `bar` wide.
    fn window(bar: f32) -> DrawList {
        let mut list = DrawList::new();
        list.rect(SPOT, Color::WHITE);
        list.part(Part::Output(1), |list| list.rect(SPOT, RED));
        list.part(Part::Sidebar, |list| {
            list.rect(SPOT, Color::WHITE);
            list.rect(Rect::new(0.0, 0.0, bar, 2.0), RED);
        });
        list
    }

    // Each run is made into the number of the making that made it, so
    // one that was kept has an older number.
    struct Making {
        kept: Kept<u32>,
        made: u32,
    }

    impl Making {
        const fn new() -> Self {
            Self {
                kept: Kept::new(),
                made: 0,
            }
        }

        fn take(&mut self, list: DrawList, made_for: MadeFor) -> Vec<u32> {
            let made = &mut self.made;
            self.kept.take(list, made_for, |_, _| {
                *made += 1;
                *made
            });
            self.kept.made().copied().collect()
        }
    }

    #[test]
    fn a_list_that_is_the_list_before_it_makes_nothing_again() {
        let mut making = Making::new();
        assert_eq!(making.take(window(4.0), AT), [1, 2, 3]);
        assert_eq!(making.take(window(4.0), AT), [1, 2, 3]);
    }

    #[test]
    fn only_the_part_that_is_not_what_it_was_is_made_again() {
        let mut making = Making::new();
        let _first = making.take(window(4.0), AT);
        assert_eq!(making.take(window(5.0), AT), [1, 2, 4], "the sidebar's");
        let mut clipped = DrawList::new();
        clipped.clip(SPOT, |list| list.rect(SPOT, Color::WHITE));
        clipped.part(Part::Output(1), |list| list.rect(SPOT, RED));
        let was_kept = making.take(clipped, AT);
        assert_eq!(was_kept, [5, 2], "the same item in another clip");
    }

    #[test]
    fn a_part_keeps_what_it_made_wherever_in_the_list_it_comes() {
        let mut making = Making::new();
        let _first = making.take(window(4.0), AT);
        let mut list = DrawList::new();
        list.part(Part::Menu, |list| list.rect(SPOT, RED));
        list.append(window(4.0));
        assert_eq!(making.take(list, AT), [4, 1, 2, 3]);
        assert_eq!(
            making.take(window(4.0), AT),
            [1, 2, 3],
            "the menu is let go"
        );
        let mut again = DrawList::new();
        again.part(Part::Menu, |menu| menu.rect(SPOT, RED));
        assert_eq!(
            making.take(again, AT),
            [5],
            "and is made anew when it is back"
        );
    }

    #[test]
    fn nothing_stands_for_another_scale_another_size_or_once_forgotten() {
        let mut making = Making::new();
        let _first = making.take(window(4.0), AT);
        let larger = MadeFor {
            scale: Scale(1.0),
            ..AT
        };
        assert_eq!(making.take(window(4.0), larger), [4, 5, 6]);
        let wider = MadeFor {
            width: 801,
            ..larger
        };
        assert_eq!(making.take(window(4.0), wider), [7, 8, 9]);
        making.kept.forget();
        assert_eq!(making.take(window(4.0), wider), [10, 11, 12]);
        assert_eq!(making.take(window(4.0), wider), [10, 11, 12]);
    }

    #[test]
    fn a_part_made_again_is_handed_what_it_was_made_into_before() {
        let mut kept = Kept::new();
        let mut handed = Vec::new();
        for bar in [4.0, 5.0] {
            kept.take(window(bar), AT, |run, before: Option<Option<Part>>| {
                handed.push(before);
                run.part
            });
        }
        let sidebar = Some(Part::Sidebar);
        assert_eq!(handed, [None, None, None, Some(sidebar)]);
    }

    #[test]
    fn two_runs_of_one_name_are_both_drawn() {
        let mut making = Making::new();
        let twice = || {
            let mut list = DrawList::new();
            list.part(Part::Notice, |list| list.rect(SPOT, RED));
            list.part(Part::Notice, |list| list.rect(SPOT, Color::WHITE));
            list
        };
        assert_eq!(making.take(twice(), AT), [1, 2]);
        assert_eq!(making.take(twice(), AT).len(), 2);
    }
}
