# flux-renderer

Drawing with the GPU. The only crate that names
wgpu, and no wgpu type is in its public API. It does not depend on
`flux-window`: `Renderer::new` takes any window that gives raw
handles, plus its size in pixels, its scale and the terminal's
face. `Renderer::draw`
takes a background `Color` and a `DrawList` of colored `Rect`s,
lines of `Text`, `Icon`s and grids of cells, in points and drawn
in the order added,
all in one instanced draw call (`quads.rs`, the pipeline and an
instance's bytes; `quad.rs`, the values the rest of the crate
names: `Quad`, `Shape`, `PixelRect`; `shaders/quad.wgsl`).
`to_quads.rs` turns a draw list's items into the quads that draw
them (`ToQuads`, which borrows the atlas, the glyphs and the icons
for one list): a new kind of item gets its arm there, and what
the arm needs more than a few lines for is a file of its own, as
a grid of cells is (`cell_grid.rs`).
`renderer.rs` keeps the surface and the frame, and `gpu.rs` opens
the GPU.
A clip is each quad's own: the rect its item shows inside, in
pixels (every pixel there is, `PixelRect::EVERYWHERE`, for an item
with none), sent with the instance, and the shader draws no pixel
outside it. So a frame is one draw call whatever its clips, with
no scissor and no second pass, and an instance is 112 bytes (96
before it carried a clip). `clip.rs` (`Clipped`) is where an
item's quads go: each is given the item's clip, its edges on
whole pixels as a rect's are, and a quad wholly outside it is
left out and makes no instance. The old Flux had no clip: a row
that would have crossed its pane's foot was not drawn.
The scale makes them pixels there, each edge on the nearest whole
pixel (`PixelRect`, the renderer's own). A rect may have round
corners (`rounded`) and an `Outline` just inside its edge
(`outlined`), drawn by the old Flux's shader math, each edge smooth
across one pixel. Text is
the old Flux's, ported: cosmic-text finds the system's fonts
(`.SF NS` on a Mac), shapes and rasterizes (`glyphs.rs`), and each
glyph is kept the first time in one 2048-pixel texture packed by
etagere (`atlas.rs`, `pixels.rs`). A rect samples a white pixel of
that texture, so rects and glyphs share the one pipeline and keep
their order. An `Icon` is a name from `flux-drawlist`; `icons.rs`
maps it to one of Lucide's SVG files (`lucide/`, with its license),
drawn by resvg at the size it is asked for, in the color it is
given, and kept in the same texture. The only crate that names
cosmic-text or resvg, and none of their types is in the public API.
A view's `Font` names a face; `glyphs.rs` maps `Face::Ui` to the one
family it loads, and `Face::Mono` to the terminal's family, at the
font's weight and slant. The renderer is told that
family when it is made (`flux-font`'s `TerminalFace`), with how
far apart the terminal's lines are; no method changes it yet.
Where the family is not installed another stands in (`mono.rs`,
the old Flux's order): the first installed of Menlo, DejaVu Sans
Mono, Liberation Mono, Noto Sans Mono, Monaco and Courier New,
else the installed monospace family first by name. That is said
once, as a warning naming both. With no monospace font at all it
is an error in the log, and whatever the system gives is drawn.
Views lay text out before it is drawn and cannot
shape it, so `Renderer` implements `flux-font`'s `Measure`, with the
shaping it draws with. Its `cell` (`cell.rs`) is the terminal's
cell in whole pixels: across, how far one letter of the
terminal's family moves the pen at the size asked for and the
scale, to the nearest pixel; down, the size times the line
spacing times the scale, to the nearest pixel; never less than
one pixel either way; handed back in points. The old Flux's cell
was the font's own advance, a fraction of a pixel, and its
columns were of unequal widths for it. The last cell measured is
kept, as views ask at every layout. Each new one, for another
size or another scale, is named in the log: its pixels, its
points and the family really used. A line of `Text` in the
terminal's face is drawn in a line box exactly as tall as the
cell (`cell::height`, the one rule for both), so a glyph sits in
its cell as the settings' line height puts it; a line in
`Face::Ui` keeps its `LINE_SPACING` box. Along the line such text
is still shaped as the font advances: what is placed by the cell
is a grid of cells.
`Renderer` implements `flux-font`'s `CellPixels` too:
`cell_pixels` gives that cell before it is handed back in
points, the `PixelSize` it was worked out as, at the scale of
the moment (`Cells::pixels`, which `cell` and `cell_grid.rs`
both go through). So the cell a shell's PTY is told is the cell
a grid is drawn with, and nobody turns points back into pixels
to say it.
A `CellGrid` is drawn by `cell_grid.rs`. The grid's corner goes
on a whole pixel once, and each cell is whole cells from it,
across and down, so every cell's edge is on a pixel: column 80
starts 80 cells from the grid's first pixel and row 24 is 24
cells down at scales 1, 1.5 and 2, from a corner half a pixel in
as from a whole one. (Each column or row put on its own nearest
pixel would go a pixel to and fro where the corner is half way
between two: rows 24 and 26 pixels apart at a scale of 1.5. The
old Flux's cells were part pixels wide, and it nudged each edge
onto a pixel as it drew: its `snap.rs`, not ported.) A whole
`Fill` is
one quad however many columns it spans, on those same pixel
cells, so two fills side by side or one above the other share an
edge and leave no gap and no pixel drawn twice. Which fills come
before the grid's characters and which after is the fill's own to
say (`over_text`), and no rule here turns on a cursor or a kind.
A fill of another kind is part of those same pixels
(`cell_fill.rs`, `areas`, which is pure and tested with no GPU):
every part's edges are the span's own or a whole number of
pixels from one, so no part is off the cell's pixels at any
scale, and none is outside the span however thick. How thick a
line is, is not the renderer's to say: the fill says it, in
points, and the renderer only makes it pixels, to the nearest
whole one and one at least, so no line is part of a pixel and
none is gone at a small scale, and cuts it to the span, so a
line asked for thicker than its cell is the cell. A border is
four quads that share
no pixel, the top and the foot from side to side and the left
and the right between them, so a color that is part clear is as
clear at the corners as along the sides. A part with no pixel in
it makes no quad. A cell's glyphs are
shaped alone, in a line box as tall as the cell, and placed from
the cell's top left, never by the font's advance. All text in the
terminal's face stands on one baseline, whatever font each
character comes from: that of one letter of the terminal's family
(`Glyphs::mono_baseline`), the old Flux's rule. The shaper gives
each font a baseline by its own height, and Menlo has no Chinese,
Japanese or Korean: on a Mac those came from four other fonts,
which stood up to three pixels apart at a scale of 2. A wide
character
starts at its first cell's left edge, as the old Flux had it, so
what room its font leaves of the two cells is on its right. A
cell that says `within` is cut at the sides of its columns and
not at its top or foot, by its quads' clip: half a character does
not lie over the next one, where the old Flux painted the next
cell over it. No glyph is made smaller to fit: every Chinese,
Japanese and Korean one measured fits two of Menlo's cells, and
an emoji, which may not, is its own step's. In a font whose cell
is under half its size a wide character is cut. A character the
terminal gives one cell, whose glyph in another font is wider,
says no `within` and lies over the next cell: that is the emoji
step's too. (The cut by a clip, that nothing is shrunk yet, and
that a plain line of `Text` in the terminal's face stands on that
one baseline as a cell does, are Claude's, not yet read by Matt.)
`Glyphs::cell` keeps them (`cell_glyphs.rs`), as the old Flux's
`joined` kept a cluster's: a character or a cluster is shaped the
first time it is met at a size, weight, slant and scale, and
after that a frame is one lookup for each cell and no shaping.
`Glyphs` owns both things kept of the atlas, each glyph's place
in it and each cell's glyphs, and `Glyphs::clear` empties both;
nothing calls it yet, as nothing changes the font.
A block element (U+2580 to U+259F: halves, eighths, quadrants,
shades, the full block) and a box drawing line (U+2500 to U+257F,
but for the three diagonals) are drawn by rule and not by the
font, the old Flux's way: the font's own is the size of its ink,
so in a cell three times a letter's height a block is a thin band
and a box is in pieces. `ruled.rs`
is the pure part, with no GPU: `parts` is handed a character and
the cell's size in pixels, and gives the rects of whole pixels it
covers, each a `Part` with its share of the text's color, or none
for a character the font draws. A letter costs it one compare. No
two parts of a character share a pixel, so a color that is part
clear is the same at a join as along a line. The one exception is
a block of three quadrants in a cell one pixel wide or tall, whose
two parts are then on the same pixels.
`ruled/blocks.rs` reads the table of the 32 (`BLOCKS` in
`constants/blocks.rs`), each one rect or two in eighths of the cell.
Every split is made by one rule that drops the fraction (`cut`),
so `▀` meets `▄` and `▌` meets `▐` at every size, and a piece the
cut leaves no pixel keeps one. The old Flux's nudging of a
shape's edges is not ported: a cell here is whole pixels.
`ruled/lines.rs` reads the table of the 128 lines (`LINES` in
`constants/lines.rs`, the old Flux's): four arms from the middle
of the cell to its edges, each none, light, heavy or double; or a
line in dashes, cut by the same `cut` and counted from the cell's
near edge, where the old Flux counted from the far one (Claude's,
not yet read by Matt); or a round corner. A light
line is an eighth of the cell's width, to the nearest pixel and
one at least, down the cell as across it; a heavy one is twice
that, and a double one two light strokes with a light gap. Every
line is on the middle of the cell by one rule (`band`) and runs to
its edge, so it meets its neighbor's. The joins are the old
Flux's to the pixel wherever a double line fits its cell, but not
how they are made: the old one drew each arm whole, so nearly
every line covered its middle twice. Here the lines cut a cell
into five zones each way, the arms say which of the 25 are inked,
and each run of those is one part: `─` is one, `┼` three, and `╬`
eight, the most. (The zones are Claude's, not yet read by Matt.)
A rounded corner (`╭╮╯╰`, `ruled/arcs.rs`) is a true arc, where
the old Flux drew it square: a part with a `Bend`, drawn as one
quad, the border of a clear round box larger than its cell, by the
shader's round corners as they were, and seen only through the
part's rect. For that a quad may have a clip of its own, which
`clip.rs` cuts by its item's. The arc's outer edges are the square
corner's, and its radius is a pixel short of the cell's nearer
edge, so where it leaves the cell it is a straight line on its
neighbor's own pixels; in a tall cell the rest of the leg is
straight. (That it is an arc so made, and its radius, are
Claude's, not yet read by Matt.)
`cell_grid.rs` puts the parts where the cell's glyphs would go,
between the same fills: nothing is shaped and nothing goes in the atlas,
and weight and slant change nothing. A block in a cluster (a
selector after it) is the font's, and so is one in a line of
`Text`, which has no cell.
A shade (`░▒▓`) is the whole cell in the text's color, a quarter,
a half or three quarters opaque, and the GPU lays it over what is
behind the cell, which a cell is not told. That is the color the
old Flux mixed itself, to a step of 255, as the frame's format is
not sRGB and so blends the numbers a color is written in. (That
the GPU mixes a shade is Claude's, not yet read by Matt.)
Accepted (Claude's, not yet read by Matt): a block cursor on a
lone `█` shows as no block where the theme's `cursor_text` is its
background; an underline, a bar or a border, drawn over the `█`,
is not seen where the `█` is in the theme's `cursor` color, which
in the default theme is plain text's. A
selection, when it comes, is a fill too, so a selected `█` would
show none: the step that builds selection must tint the text's
color of these characters, as the old Flux did (`ruled_ink`). In a
cell under 8 pixels wide `▏` is as wide as `▎`, and in one under 8
tall (14 points at a line height of 0.5 and a scale of 1) `▇` is
the whole cell, over the row `▔` keeps. A heavy and a light line
are half a pixel off each other's middle at some sizes; the dashes
of one cell are not all as long as each other, and run together in
one of fewer than two pixels a dash; and in a cell of a few pixels
a stroke of a double line may find no room and is left out. The
diagonals (`╱╲╳`), Powerline and braille are the font's.
The snapshot example (`examples/snapshot/`, a file for each
scene) draws a scene to a PNG at a scale: `shapes` at 1 when
neither is named, and `card`, a terminal's test card of 80
columns by 24 rows, with a ruler along the top, the four looks, a
row of full blocks over a row of every block element in turn, two
rows of every box drawing character,
fills (the paper, a fill a row; one
behind a run of characters; a column and squares of one cell
each), and a clip that cuts its last column and its last row in
half.
On a Mac, while the window changes size, a frame goes up in the
same step as the window's new size (`metal.rs`: the Metal layer's
`presentsWithTransaction`), so a resize never shows a frame
stretched to fit. It is on from `resize` until `end_resize`, which
the engine calls at the next input: winit does not say when a
resize ends, macOS sends nothing but sizes during one, and a key
is an input, so no typed frame waits on the window's step. wgpu
gives that layer only through `as_hal`, which is `unsafe`: the one
`unsafe` block in Flux.
`Renderer::headless` needs
no window: its `capture` draws the same thing into a texture and
reads it back as a `Frame` of pixels, which can be written as a PNG
(`png.rs`, no image crate).
Its public face is `Renderer`, which needs a GPU, the `Frame` only
it makes, and `RenderError`: the pixel tests are `tests/capture/`,
one program named `capture` with a file for each subject (among
them that the terminal's cell is whole pixels at scales 1, 1.5
and 2, that a letter at column 80 is drawn 80 whole cells along,
as a line of `Text` and as a cell of a grid, that every column of
a full row is drawn the same a whole cell on, that a hundred rows
from a corner half a pixel in are each a whole cell below the
last, that one-cell fills side by side and down a hundred rows
from that corner leave no gap and no pixel drawn twice, that a
grid between two pixels is drawn as the grid on the nearest one,
that a glyph sits the same in a tight cell and a tall one,
that a rect, a line of text, an icon and a grid's cells and fills
are each drawn only inside their clip, in `cell_fill.rs`, at
scales 1, 1.5 and 2, that a whole fill is its cell and no pixel
more, that a foot and a left edge are whole pixels thick on the
cell's own edge, that a line is as thick as it was asked for,
one pixel at least and its cell at most, that a border leaves
the middle clear and draws no corner twice, that a later fill is over an earlier,
that a character is over a fill of any kind under the text, that
on a full block a fill of any kind over the text is its own
pixels and one under it none, that a foot over the text is over
a letter's tail, that fills over the text keep their order, and
that each kind is cut by its clip on either side of the text, in
`blocks.rs`, at those scales and at
line heights 1.2 and 3, that two by two full blocks are one rect
with no seam, that Claude Code's mascot is ink where a quadrant is
on and the background where it is off, to the pixel, and each
shade's color, and in one tall cell that a block is cut by its
clip and that bold italic changes no pixel of one, in `lines.rs`,
at those scales and line heights, that a box in each stroke is one
unbroken ring, that a table with tees and a cross has no gap, that
a part-clear color is one color on every pixel of every line, and
that an arc is its square corner at the edges it runs to and shows
nothing past its cell, in `wide.rs`, at the same, that a wide
character's ink is in its two cells and nowhere else, that ink
wider than its two cells is cut at their edge, that the
letter after it is where it is after two letters, that a cut one
is its first half (those four skipped where no font on the
machine has `世`), and that a block of two cells is every pixel of
both, and, in
`cell_pixels.rs`,
that the cell in pixels is the cell in points times the scale,
whole, at scales 1, 1.5 and 2, follows a new scale, and is the
pixels each way that one cell of a grid is drawn), and its other public
tests are four, of `RenderError`
(`tests/flux_renderer_tests.rs`). The rest stay at the foot of
their files, of what is not public: among them the parts each
kind of fill is made of (`cell_fill.rs`), those a character
drawn by rule is made of (`ruled.rs` and `ruled/`, at every width
to 40 pixels and every height to 100; and at the foot of
`constants/lines.rs`, each line of the table against its
character's Unicode name), and those that open a
GPU, and are skipped where none opens, as a pixel test is: at
the foot of `to_quads.rs`, that a list's quads, with clips and
with none, are one run in the list's order, a fill one quad
before its grid's characters or, over the text, after them, and
that a block element is rects
and no glyph; and at the foot of `quads.rs`,
that such quads are one run of instances for the one draw call.
