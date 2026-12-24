# flux-font

The font a view asks for, and the terminal's cell. A
`Font` is a `Face`, a size in points, a `Weight` (`Regular`,
`Semibold` or `Bold`) and a `Slant` (`Upright` or `Italic`). A
`Face` is a family and no more: `Ui`, that of Flux's own screens,
and `Mono`, the terminal's, which the settings name. The
terminal's four looks are its face at two weights and two slants.
`Font::ui` makes a font of Flux's own screens, upright. The match
on `Face` in the renderer is exhaustive. A header and a row are
one face at two sizes. `Measure` is what a view asks before it
draws, as it lays text out and never shapes it: a line's width in
points (`width`), the terminal's cell (`cell`), and how tall a
line's box is (`line_height`). The cell is asked by size and not
by `Font`: every weight and slant of a monospace family is one
width, and the font of Flux's own screens has no cell, so there
is no face to ask it of and no `None` for a caller to handle. A
line's height is asked of the measurer and not of the `Font`: in
the terminal's face it is the cell's height, which turns on a
setting a `Font` does not hold; in `Face::Ui` it is the size
times `LINE_SPACING`, 1.3, the old Flux's, and the rasterizer
uses the same number. The trait says both itself, so no measurer
writes the rule again. A `CellSize` is one character's room, in
points: a whole number of pixels each way at the scale it was
measured at. `CellSize::fit` says how many whole columns and rows
a room holds (`flux-math`'s `GridSize`): none where the room is
smaller than one cell or the cell has no size. A room a
thousandth of a cell short of one more still holds it
(`FIT_SLACK`): a room of whole cells, turned from pixels to
points, divides to a hair under the count. `CellPixels` is a
second trait, beside `Measure` and no part of it: `cell_pixels`
says the terminal's cell at a size in the whole pixels it is
drawn with (`flux-math`'s `PixelSize`), for a shell's PTY and
for nothing that lays out or draws. A view is handed a
`&dyn Measure`, so it cannot ask. It is here and not the
engine's own so that one made-up measurer of the tests says the
cell both ways. A `TerminalFace` is
what the renderer is told of the terminal's font when it is made,
the two things a `Font` does not hold: the family's name, and how
far apart its lines are as a multiple of the size. Loading the
font stays in the renderer. Of Flux's crates it names only
`flux-math`.
