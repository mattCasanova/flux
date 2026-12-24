# flux-math

The pure types every layer shares, as the math module
of Matt's engines: `Point` (a place), `Size`, `Rect` (a `Point` and
a `Size`, with `contains`, `intersection`, what two rects share,
and `inset`, what is left inside a `Padding`), `Padding` (the
room kept empty just inside a rect's edges: `across` at its left
and again at its right, `down` at its top and again at its
bottom), all in points; `Scale` (pixels to a
point); `GridSize` (whole cells across and down, a terminal's
columns and rows, so whatever holds a grid need not name the font
crate to say its size); `PixelSize` (whole pixels, for the window
and the renderer, and for the one pixel value that leaves them,
the terminal's cell on its way to a PTY); `TerminalSize` (a
shell's size as its PTY is told it: its `grid`, a `GridSize`,
its `cell_pixels`, one cell of it as a `PixelSize`, and its
`heights`, a `PaneHeights`: the part of a row its pane has over,
the strips' height, the box's and how it grows, which no PTY is told); four of a
terminal's rows, each its own type so a part of a row is no
bare number (`rows.rs`): `RowPart`, a part of one row, from none
to just under all of it; `RowsUp`, how far a view is
scrolled, toward older lines where it is more than none;
`RowsTall`, how tall a pane or a strip is; and `RowsDown`, how far down
a view or a column a thing is, where the three are added up; and `num`,
every number conversion that needs an `as`. Parts of a row do not add up
in a float: a tenth up three times and three tenths down leaves a hair
of the row above, and a trackpad sends such parts, its points over a
cell's height. So whatever is asked of a `RowsDown` is asked to within a
thousandth of a row (`NEAR_A_ROW` in `constants.rs`: far more than the
sums are off by, far less than a pixel), and `RowsUp::whole` counts a
row a thousandth short as whole. No view is left a hair off a row. It
depends on nothing. (The row types, that they are here, and
the thousandth are Claude's, not yet read by Matt.)
