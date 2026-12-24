# flux-blocks

The lines Flux keeps of what has left a screen's
top, pure: rows joined into lines, a line wrapped at a width,
and the store of them. It is the design's crate
(`shell-design.md`), named for the blocks that join it at T2c;
today it holds no block. Of Flux's crates it names `flux-cells`,
and `flux-math` for the two types of a terminal's rows, and no
other; it reads no clock and starts no thread. (Everything
in it is Claude's, not yet read by Matt, where it is not the
design's.)
A `Line` (`line.rs`) is one line as a program wrote it, at no
width, with private fields: its text (`text`); how the text
looks, as spans (`spans`, each a `Span`: how many characters,
in one `flux-cells` `Style`, all wide, all cut or neither; the
design's
`Run` is a command's run, which comes with blocks); how many
cells it takes on a screen wide enough for all of it (`cells`,
a wide character two); and whether it is open (`is_open`), its
rest not yet come. A screen's row is sixteen bytes a cell, and
a line of plain text is its bytes and one span. A line is made
by joining rows, and `Line::from` makes one of plain text for
whoever writes one by hand. Its `Debug` is written by hand, as
a line is what a program printed: it says how many characters,
cells and spans and whether it is open, and none of its text.
So a comparison of two lines that fails prints their counts,
and a test that needs the text asserts on `text`.
`join` (`join.rs`) makes lines of rows that left a screen,
oldest first, by what each row says: a row that wraps
(`Row::wraps`) is joined with the row after it, and one that
does not ends its line. It is handed the open line the rows go
on with, if there is one, and the last line it gives is open
where the last row wraps. A row need not be as wide as the one
before: the pieces of a line may be of two widths, where a
screen changed width between two lifts, and no width is told. A
wide character is one character of two cells, and its spacer
(`CellKind::WideSpacer`) is no character. The spacer at a row's
edge (`EdgeSpacer`) is dropped: it is one width's wrap and no
part of the line. A wide character that is cut is one character
of one cell, so all after it stays in its column. It still asks a
row for two columns of room, as the library has it do, and with
one left goes to the next row; one that was the last of its row
asks for its one (`Takes`). So any line wrapped at the width it
was written at is the rows it was, with the one exception that
follows. (Claude's, not yet read by Matt.) Not solved: a wide
character that did not fit its row, and was then erased whole
from the start of the next, leaves its spacer at the edge; the
spacer is dropped, and what follows on the line is kept a column
to the left. A blank at the end of a row that wraps is a
space in the middle of its line and is kept; the blanks a line
ends in were trimmed by the screen. A spacer with no wide
character before it, what an overwritten half leaves, is kept
as the blank it is, so the cells after it stay in their
columns.
`wrap` (`wrap.rs`) gives a line as rows at a width, and its
rule is the one the terminal's library wraps a screen's own
lines by at a new width (`alacritty_terminal` 0.26.0,
`grid/resize.rs`), so the lines kept and the lines on screen
break at the same places. A row takes cells until it is full.
A wide character that would have its first cell in a row's last
column leaves a spacer there and starts the next row
(`shrink_columns`, lines 289 to 298; `grow_columns`, lines 149
to 162), and a spacer another width left is gone (lines 136 to
143 and 300 to 312), which a line holds none of. The spacer is
a plain cell, as the library's own wrap makes it. Every row but
the last is the width's cells and says it wraps; the last is
what is left, and one row of no cells for an empty line; an
open line's last row says it wraps too. A width under two is
taken as two (`LEAST_WIDTH`). `rows_at` says how many rows a
line is at a width with none made, counted a span at a time.
A `Scrollback` (`scrollback.rs`) is the store: lines oldest
first. `keep` takes rows a screen gave up and joins them on,
the first onto the last line where that one is open (the
screen's `lift` takes rows out of it, and this takes them in).
It holds
a budget of lines, which it is made with, and past it the
oldest go: said at debug, once until there is room again and
not once a line. A budget of none keeps nothing: no line, and
no open part of a line still being written, so what comes of
that line later is joined onto nothing and is not kept either.
A line kept has a number: how many lines were kept before it,
counted since the store was made, those since gone among them.
So a line's number outlives the budget, and outlives a `wipe`:
it is the number of the lines gone and the line's place among
those still kept, and none is stored with a line.
It has a
floor: `floor_here` puts it after the last line, and the lines
under it are kept and are not where a view rests, which is what
a program's clear of its screen asks. The floor is a line's
number, so nothing changes it as the oldest lines go; `floor`
gives it as a `Place`, the oldest line kept where its own has
gone. `wipe` empties the store and puts the floor at its end.
`foot` gives the last rows of the lines since the floor at a
width, as many as asked for, with only the lines it shows
wrapped: what a view at rest draws above its screen.
A `Place` (`place.rs`) is a place in the text kept: a line's
number and how many cells into that line, and nothing else. It
has no part of a row and no `f32` in it, so two are equal or
one is before the other (`Eq`, `Ord`, an earlier line first and
in one line the fewer cells in): a block's start, a selection's
end and a search hit will each be one. Cells into its line, and
not a row of it, so it is in the same text at any width: at a
new width it is in the row that holds that cell. It is a value
that is only handed back. Where a view's top is, is a type of
its own, a `ViewTop` (`view_top.rs`): the place its first row
starts at, and how much of that row is off the view's top
(`part`, a `flux-math` `RowPart`); `ViewTop::at` makes one
with none off.
A `Column` (`column.rs`; `Scrollback::column` makes one; the
name is a stand-in until Matt chooses) is all
there is to scroll through at a width, top first: every line
kept, under the floor or not, wrapped at that width, and under
them rows it is handed as they are, which are the rows that
have not left the screen yet. Those rows have places too, each
the place it will have once kept (the number its line will
have, and its cells into that line, after the open line where
it goes on with one). So a place is the same place before a
lift and after, but only while the rows not yet lifted leave
the screen by its top as they are: a program that inserts or
deletes lines, scrolls a region or erases changes which line
each of them is. For scrolling that is harmless, a view a few
rows off; it will matter for a selection, which must stay on
its text. `rows_from` gives the rows from a place down,
as many as asked for (an `InView`, which also says which of
them a row of those handed in is, for a cursor). `moved` gives
the view's top so many rows from another (`flux-math`'s
`RowsUp`, parts of a row and all), or none where it stays: up
no further than the column's first row with none of it off,
and down no further than its last. `top_of_last` is the place
a view of so many rows has its top at with its foot at the
column's foot, and `is_above` says whether one place's row is
above another's. A
place is found as the last row that starts at or before it,
and the first row where none does: so a place whose line went
past the budget is the oldest row kept.
Nothing counts every line, and a line is wrapped only to be
shown. A place's line is found by its number, with nothing
walked, and its row of that line is counted, a span at a time
as `rows_at` counts (`wrap.rs`: `row_of`, the row that holds a
cell, and `start_of`, the cells a row starts at, each held to
what `wrap` makes by a test at that file's foot). A move walks
only the lines it crosses, counted and not wrapped. Rows from
a place wrap the lines in view, each once, and no others. So a
scroll, and the look at a scrolled view after each feed, wrap
nothing; a frame wraps what it shows. One cost is left: a line
is wrapped whole, so one very long line in view is wrapped in
full, once a frame, for the rows of it that show.
`Scrollback`'s `Debug` says
how many lines and none of them, as a line is what a program
printed. (The floor is the design's, and that scrolling
reaches under it. How a place is made, the two types, and that
the rows under the lines kept have places, are Claude's, not
yet read by Matt.)
What is lost on the way: a cell holds one character, so an
accent that combines with a letter and a link are not in a
lifted row, and do not reach the lines kept until a cell holds
them (the design's, restated).
Its public tests are `tests/flux_blocks_tests/`, a file for
each subject: `join.rs`, `wrap.rs` (among them that any line
wrapped at any width and joined again is the line, and that any
rows of a screen, cut characters among them, joined and wrapped
at its own width are those rows, with dice of
a fixed seed), `scrollback.rs`, `seam.rs` and `column.rs`: a
line's number once older lines have gone, the floor after
that, a place at a new width, the rows under the lines kept
and their places before and after they are kept, a move up
and down across wrapped lines to both ends, tenths and thirds
of a row that come back to the row they left, a place whose
line has gone, and, with dice of a fixed seed, that a move
through any lines at any width lands on the row that many
away. Those at the foot of `scrollback.rs` and `column.rs`
count the lines wrapped: by a foot and by the rows from a
place, of a hundred thousand kept, and none to find a place in
a line of forty rows, which is wrapped once to show it. The
one at the foot of `wrap.rs` holds the two counts to `wrap`.
