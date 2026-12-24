# flux-drawlist

What a view asks the renderer to draw. A `DrawList`
holds colored rects, lines of `Text`, `Icon` names and grids of a
terminal's cells, in points, in the order added. `Text` holds a
`Font` and a `Color`. An
`Outline` is a stroke just inside a rect. An `Icon` is a name
(`PanelLeft`, `Plus`, `Search`,
`SquareTerminal`); the renderer maps the name to Lucide's SVG.
A `CellGrid` (`cells.rs`) is a terminal's cells as one item: where
the top left of row 0, column 0 is, the size of the terminal's
font, its rows and its fills. It is one item, and not a row an
item, as a cell is a whole number of pixels: only the grid as a
whole can be put on the screen's pixels, and a view, which does
not know the scale, could not keep rows it placed in points a
whole cell apart. A `CellRow` says which row it is and holds its
cells; a `Cell` says its column, what it draws (`CellText`: a
character, or a cluster, the few code points that draw as one,
shared so a copy of it copies no letters), its color, its weight
and its slant. A row or a cell that draws nothing is not in its
grid. Each character is drawn in its column's cell, never where
the font would have moved the pen. `Cell::new` takes a `char` or
a cluster's `&str` and is regular and upright; `bold()` and
`italic()` give the cell back changed. A cell is made that way
and not field by field, so a field a later step adds (a line
under it) changes no cell already written. `within(columns)`
keeps its ink to that many columns from its own: two for a wide
character, one for a wide one that has lost its second cell. A
letter says nothing, and may lean past its cell (Claude's, not
yet read by Matt). A `Fill` is a color on some columns of one row (a
cell's background, a cursor, later a selection), made by
`Fill::new`. Which part of those columns it colors is its
`FillKind`: all of them (`Whole`, what `Fill::new` makes), a
line along their foot (`Foot`), a line down their left edge
(`LeftEdge`), or a line round them with the middle left clear
(`Border`); `of_kind` gives the fill back as another. Each of
the three lines says how thick it is (`thickness`), in points
as every length of a draw list is: how thick a line is, is a
look, and so its view's to say, and the next lines to come
(under text being composed, under underlined text) will each
say their own. Whoever draws it makes that whole pixels of the
cell's own. A cursor is such
a fill, and no rect of a view's. A fill is drawn under the
grid's characters, or over them where it asks to be
(`over_text`): the fills under, then every character, then the
fills over, each in the order added, a later one over an
earlier. Which side is a fact of the fill and not of its kind,
and its view's to say.
(Claude's, not yet read by Matt. The old Flux drew its
underline cursor over the letter too.) Whatever must line up with
cells is the grid's and never a rect of the view's: a rect is
placed in points, and its edge can fall a pixel off a cell's.
`DrawList::clip` takes a rect and a closure: whatever the closure
adds shows only inside the rect, and inside another clip only
where the two overlap. A closure, and not a clip set and later
unset, so none can be left on for what is added next. Each item
keeps the rect it shows inside, worked out when it is added
(`clipped` gives each item with its own), so whoever draws the
list has one rect for each thing and no nesting to work out.
Clips that share nothing leave a rect with no size, and what is
added in it shows nowhere.
Views depend on this and on `flux-font`, not on the renderer. The
renderer walks the list and never sees a view.
