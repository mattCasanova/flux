# flux-cells

What one cell of a terminal's screen holds, a row
of them, and the cursor among them, as the old Flux's
`flux-types` had its `cells.rs`. A
`Cell` is one character and how a program asked for it to look,
with private fields. It is made by `Cell::new`, in the default
colors and with no mark, and changed by methods that give the
cell back: `with_foreground`, `with_background` and `with`, which
takes a `Mark`. Each is read back (`character`, `foreground`,
`background`, and `has` for a mark), so what a later step adds
changes no caller. A color is the program's word and not a color
to draw (`CellColor`, `color.rs`): `Default`, one of the 256 by
its number (`Indexed`), or a red, a green and a blue (`Rgb`).
There is one way to say a color: red asked for by its name
(`CSI 31 m`) and color 1 of the 256 are one color, and compare
equal. `Ansi` is names for the first sixteen (`ALL` of them in
order, each one's `number`, and `color`, or `CellColor::from`,
which makes the color of it), for whoever writes a color by hand
and reads it better by name: no cell holds one. What a color is
drawn as is the theme's to say, by whoever draws: this crate
names no theme, so a theme changed later recolors what is
already on screen. A `Mark` (`marks.rs`) is one thing a program
asked of a cell's text besides its colors, a value: `Bold`,
`Italic`, `Dim`, `Inverse` (its two colors swapped) and `Hidden`,
with `ALL` of them, so whoever has a table of marks (the screen's
flags, the test card's names) holds a `Mark` in it and no
function. A cell's marks are bits of one byte, private, so a
cell is 16 bytes, where one character was 4. Underlines, a line
through, blinking and a link are not a cell's yet.
A cell's two colors and its marks are one value besides, a
`Style` (`style.rs`), with private fields: `Cell::style` gives
it, `styled` gives the cell back in another, and a `Style` says
its `foreground`, its `background` and whether it `has` a mark.
It is what a stretch of text in one look holds once
(`flux-blocks`' `Span`), where a row holds it cell by cell. The
default is a plain cell's. It says nothing of a cell's character
or its kind. A cell holds its look as that one value, beside its
character and its kind, and its color and mark methods hand on
to it: so `styled` leaves out no part of a look, one added later
among them.
A cell also says what it is of a wide character (`kind`, a
`CellKind`, `kind.rs`; `of_kind` gives the cell back as another):
`Ordinary`, which is what `Cell::new` makes; `Wide`, the first
cell of a character two columns wide, which holds the character;
`WideSpacer`, the blank after it, which is that character's
second column; and `EdgeSpacer`, the blank a screen leaves in a
row's last column where a wide character did not fit and went to
the next row. The two spacers are told apart as they go two ways
when a line is wrapped at another width: the first goes with its
character wherever that goes, and the second is the wrap's own
and is at no other width. Neither is a character of its line's
text. A spacer is the space it holds, blank or not as any space
is. A `Wide` with a `WideSpacer` after it is one whole character.
One whose second cell was erased, or pushed past the screen's
edge, is cut: it has its one cell. `wide.rs` is the one place
that says so, over a row's cells: `is_whole`, asked of the cells
from the character on, and `columns_of`, the columns of the
character over a column. `Row::trimmed`, the lines kept
(`flux-blocks`) and the views ask it. (That the rule's home is
here is Claude's, not yet read by Matt.)
`Cell::BLANK` is the space. `is_blank` says a cell draws
nothing: a space on the default background with no mark a space
shows. A space with a background of its own is a part of a
colored bar, and a space with its colors swapped stands on the
text's color: neither is blank. A space's foreground and its
other marks show nothing, and such a space is blank. A hidden
character is not: it is still there. `shows_its_character` says
whether a cell's character is drawn: not a space's, and not a
hidden one's. Which marks a space shows and which keep a
character from being drawn are said once, beside the marks
(`Mark`'s two private matches, with every mark named), and both
questions are asked of the cell: `is_blank` by whoever trims a
row, `shows_its_character` by whoever draws. A mark added later
(a line under the text) stops the build there, in the one place.
A `Row` is one line's cells
from its first column, as many as were written: it may be shorter
than the screen is wide. `Row::trimmed` makes one of a line's
cells as far as the last that is not blank, so a bar that runs to
the screen's edge is kept whole. The blank after a wide
character is kept with it though it is the row's last cell: it
is half of what the program wrote, and a row's cells do not
turn on what color that half is in. `Row::from` makes one of a
line of text, a cell a character. A row says whether its line
goes on in the row after it (`wraps`), as text that met a
screen's edge does. Every way of making a row makes one that
ends its line, and `wrapping` gives the row back as one that
goes on, as `with` gives a cell back: `Row::new(cells).wrapping()`
is every cell it was handed, with none trimmed. A blank at the
end of such a row is a space in the middle of its line, and
trimmed it would be gone from it. So a row that wraps is as
many cells as the screen was wide when it wrapped, and whoever
joins rows into a line needs no width told beside them. The
blanks draw nothing,
so nothing drawn turns on it. A `Cursor` (`cursor.rs`) is where
a program's cursor is and how the program left it, a value with
private fields: its column and its row on the screen in front,
whether the program shows it (`shown`), and the shape the
program asked for, if it asked (`asked`, a `CursorShape`:
`Block`, `Underline` or `Bar`). It is made
by `Cursor::at`, shown and with no shape asked for, and changed
by `hidden` and `asking`, which give it back. `on_row` gives it
back on another row, as it was otherwise: a pane that draws
rows above its screen's own draws the cursor that many rows
down (`flux-terminal`). Whether a shape
blinks is not said: blinking is not built. It is here, and not
a type of each crate it passes through as `Modes` is, as a
`Row` is: the screen makes it, the frame carries it and the
views read it, each the same four facts. `is_of_a_word` says what a double
press takes, for the output and the box alike. It depends on nothing,
and a test
keeps it from naming the window, the GPU, the views or the engine
(`tests/flux_cells_tests.rs`, with its other public tests).
