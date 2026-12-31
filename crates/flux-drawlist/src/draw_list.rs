use flux_color::Color;
use flux_font::Font;
use flux_math::{Point, Rect};

use crate::cells::CellGrid;
use crate::icon::Icon;
use crate::part::{Part, Run};

// One line. Its origin is the top left of its line box, not its
// baseline.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub content: String,
    pub origin: Point,
    pub font: Font,
    pub color: Color,
}

// A line just inside a box's edge, following its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub width: f32,
    pub color: Color,
}

// What a box casts on what is under it: how far it spreads past the box's
// edge, fading as it goes, and how far right and down of the box it falls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub blur: f32,
    pub right: f32,
    pub down: f32,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Rect {
        rect: Rect,
        color: Color,
        radius: f32,
        outline: Option<Outline>,
    },
    // `rect` is the box that casts it, and `radius` that box's corners.
    Shadow {
        rect: Rect,
        radius: f32,
        shadow: Shadow,
    },
    Text(Text),
    Icon {
        icon: Icon,
        rect: Rect,
        color: Color,
    },
    CellGrid(CellGrid),
}

// What of a list has not been handed out as a run yet.
struct Rest {
    items: std::vec::IntoIter<Item>,
    clips: std::vec::IntoIter<Option<Rect>>,
}

impl Rest {
    // The next `many` items, or as many as are left. None where that is
    // none of them.
    fn run(&mut self, part: Option<Part>, many: usize) -> Option<Run> {
        let items: Vec<Item> = self.items.by_ref().take(many).collect();
        let clips = self.clips.by_ref().take(many).collect();
        (!items.is_empty()).then_some(Run { part, items, clips })
    }
}

// In points, drawn in the order added: a later item covers an earlier
// one, text and rects alike.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawList {
    items: Vec<Item>,
    // One for each item, in step with `items`: the rect it shows
    // inside, as it was when the item was added.
    clips: Vec<Option<Rect>>,
    clip: Option<Rect>,
    // The parts that have ended, in the list's order, each with where its
    // items begin and end. None lies inside another.
    parts: Vec<(Part, usize, usize)>,
    // Whether what is added now is of a part that has not ended yet.
    in_a_part: bool,
}

impl DrawList {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: Vec::new(),
            clips: Vec::new(),
            clip: None,
            parts: Vec::new(),
            in_a_part: false,
        }
    }

    // Whatever `draw` adds is one part, by this name. A closure as a clip
    // is, so a part ends where the closure does. One opened inside another
    // is of the outer one: parts lie side by side. With no name it is of
    // whatever it is added in.
    pub fn part<P, D, R>(&mut self, part: P, draw: D) -> R
    where
        P: Into<Option<Part>>,
        D: FnOnce(&mut Self) -> R,
    {
        let (false, Some(named)) = (self.in_a_part, part.into()) else {
            return draw(self);
        };
        let from = self.items.len();
        self.in_a_part = true;
        let drawn = draw(self);
        self.in_a_part = false;
        self.parts.push((named, from, self.items.len()));
        drawn
    }

    // Whatever `draw` adds shows only inside `rect`. Inside another
    // clip it shows only where the two overlap. A closure, and not a
    // clip set and later unset: the clip ends where the closure does,
    // so none can be left on for whatever is added next.
    pub fn clip<D, R>(&mut self, rect: Rect, draw: D) -> R
    where
        D: FnOnce(&mut Self) -> R,
    {
        let outer = self.clip;
        self.clip = Some(outer.map_or(rect, |outer| outer.intersection(rect)));
        let drawn = draw(self);
        self.clip = outer;
        drawn
    }

    pub fn rect(&mut self, rect: Rect, color: Color) {
        self.outlined(rect, 0.0, color, None);
    }

    // A radius past half the rect's shorter side stops there: a
    // square becomes a disc, a longer rect a pill.
    pub fn rounded(&mut self, rect: Rect, radius: f32, color: Color) {
        self.outlined(rect, radius, color, None);
    }

    pub fn outlined(&mut self, rect: Rect, radius: f32, color: Color, outline: Option<Outline>) {
        self.add(Item::Rect {
            rect,
            color,
            radius,
            outline,
        });
    }

    // Added before the box that casts it, which then lies on it.
    pub fn shadow(&mut self, rect: Rect, radius: f32, shadow: Shadow) {
        self.add(Item::Shadow {
            rect,
            radius,
            shadow,
        });
    }

    pub fn text(&mut self, text: Text) {
        self.add(Item::Text(text));
    }

    // Drawn in the largest square that fits the rect, in its middle.
    pub fn icon(&mut self, icon: Icon, rect: Rect, color: Color) {
        self.add(Item::Icon { icon, rect, color });
    }

    pub fn cell_grid(&mut self, grid: CellGrid) {
        self.add(Item::CellGrid(grid));
    }

    // The same list `by` times as large: what was laid out at one size,
    // drawn at another. Every place and length grows, and so does a line
    // of text, in either face. A grid of the terminal's cells keeps its
    // text's size, and its cells stay as large as the measurer says: only
    // where it is moves.
    #[must_use]
    pub fn zoomed(mut self, by: f32) -> Self {
        for item in &mut self.items {
            match item {
                Item::Rect {
                    rect,
                    radius,
                    outline,
                    ..
                } => {
                    *rect = rect.scaled(by);
                    *radius *= by;
                    if let Some(outline) = outline {
                        outline.width *= by;
                    }
                }
                Item::Shadow {
                    rect,
                    radius,
                    shadow,
                } => {
                    *rect = rect.scaled(by);
                    *radius *= by;
                    shadow.blur *= by;
                    shadow.right *= by;
                    shadow.down *= by;
                }
                Item::Text(text) => {
                    text.origin = text.origin.scaled(by);
                    text.font.size *= by;
                }
                Item::Icon { rect, .. } => *rect = rect.scaled(by),
                Item::CellGrid(grid) => grid.origin = grid.origin.scaled(by),
            }
        }
        for clip in self.clips.iter_mut().flatten() {
            *clip = clip.scaled(by);
        }
        self.clip = self.clip.map(|clip| clip.scaled(by));
        self
    }

    // Everything of another list, after everything of this one. Each item
    // shows inside the clip it was added in there, and inside the one that
    // is open here.
    pub fn append(&mut self, other: Self) {
        // Its parts come with it, unless a part is open here, which they
        // would lie inside.
        if !self.in_a_part {
            let before = self.items.len();
            self.parts.extend(
                other
                    .parts
                    .iter()
                    .map(|(part, from, to)| (*part, before + from, before + to)),
            );
        }
        for (item, clip) in other.items.into_iter().zip(other.clips) {
            let within = match (self.clip, clip) {
                (Some(outer), Some(inner)) => Some(outer.intersection(inner)),
                (outer, inner) => outer.or(inner),
            };
            self.items.push(item);
            self.clips.push(within);
        }
    }

    fn add(&mut self, item: Item) {
        self.items.push(item);
        self.clips.push(self.clip);
    }

    // What a view drew, for its tests. Every rect, square or not.
    pub fn rects(&self) -> impl Iterator<Item = (Rect, Color)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Rect { rect, color, .. } => Some((*rect, *color)),
            Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } | Item::CellGrid(_) => None,
        })
    }

    // Only the rects with round corners or an outline, with both.
    pub fn shaped(&self) -> impl Iterator<Item = (Rect, f32, Option<Outline>)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Rect {
                rect,
                radius,
                outline,
                ..
            } if *radius > 0.0 || outline.is_some() => Some((*rect, *radius, *outline)),
            Item::Rect { .. }
            | Item::Shadow { .. }
            | Item::Text(_)
            | Item::Icon { .. }
            | Item::CellGrid(_) => None,
        })
    }

    pub fn shadows(&self) -> impl Iterator<Item = (Rect, f32, Shadow)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Shadow {
                rect,
                radius,
                shadow,
            } => Some((*rect, *radius, *shadow)),
            Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } | Item::CellGrid(_) => None,
        })
    }

    pub fn texts(&self) -> impl Iterator<Item = &Text> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Text(text) => Some(text),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Icon { .. } | Item::CellGrid(_) => None,
        })
    }

    pub fn icons(&self) -> impl Iterator<Item = (Icon, Rect, Color)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Icon { icon, rect, color } => Some((*icon, *rect, *color)),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::CellGrid(_) => None,
        })
    }

    pub fn cell_grids(&self) -> impl Iterator<Item = &CellGrid> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::CellGrid(grid) => Some(grid),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
    }

    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    // The whole list as its parts and what lies between them, in order.
    // Nothing is left out, and a run is never empty.
    #[must_use]
    pub fn into_runs(self) -> Vec<Run> {
        let mut rest = Rest {
            items: self.items.into_iter(),
            clips: self.clips.into_iter(),
        };
        let mut runs = Vec::with_capacity(self.parts.len() * 2 + 1);
        let mut at = 0;
        for (part, from, to) in self.parts {
            runs.extend(rest.run(None, from.saturating_sub(at)));
            runs.extend(rest.run(Some(part), to.saturating_sub(from)));
            at = to;
        }
        runs.extend(rest.run(None, usize::MAX));
        runs
    }

    // Each item with the rect it shows inside: none where no clip was
    // set, and a rect with no width or no height where the clips it
    // was added in share nothing.
    pub fn clipped(&self) -> impl Iterator<Item = (&Item, Option<Rect>)> + '_ {
        self.items.iter().zip(self.clips.iter().copied())
    }
}
