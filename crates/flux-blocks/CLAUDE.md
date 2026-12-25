# flux-blocks

The lines Flux keeps of what has left a screen, pure: rows joined
into lines, a line wrapped at a width, and the store of them, cut
into blocks. Of Flux's crates it names `flux-cells`, and
`flux-math` for the two types of a terminal's rows, and no other;
it reads no clock and starts no thread. (Everything in it is
Claude's, not yet read by Matt, where it is not the design's,
`shell-design.md`.)
A `Block` is a prompt with the line typed at it, or a command and what
it printed, or neither (a job's notice, all of a pane without marks):
- Its id is counted and never used again. Its lines are one run of
  the store's one list.
- `start_prompt` begins a prompt at a line that need not be kept yet,
  so many lines after the last kept, and `prompt_is_at` moves the last
  one: what began from there on is gone, and what is then above it is no
  prompt's. One begun where the last wrote nothing is that one.
- `start` keeps the rows it is handed in what was open before, and
  begins a command; `end` keeps them in the command that runs, and
  ends it. Both end a line left open, also with no row. An end with
  none running closes nothing and keeps its rows. A start while one
  runs ends that one, how not known (`End::NotKnown`).
- What a person or a program wrote is `HiddenBytes`: `Debug` counts it.
- `last_ended` and `last_failed`, one command until another ends well,
  outlive their blocks. `newest_prompt`, and a running title, do not.
- A prompt has the branch it was drawn on, which whoever looks it up
  tells it, with the folder that is of (`branch_is`), and goes with it.
  Before that it may show a guess, what was told of the prompt before in
  the same folder, until the next starts. One made anew there keeps its own.
- The budget is of lines, over all blocks. A block goes with its last
  line, and one that lost its first says so (`lost_lines`). One that
  runs never goes, though its lines do, nor does what begins on the
  screen. One that printed nothing goes with the line after, and a
  prompt with its command.
Limits: blocks that hold no line are not counted against the
budget, so commands with no row before or after any of them would
pile up; a prompt's row is always one. The whole of what a command
has printed is in its block only once it ended: its last rows are on
the screen until then.
A `Line` (`line.rs`) is one line as a program wrote it, at no
width: its text, how the text looks as spans, and whether it is
open, its rest not yet come. A screen's row is sixteen bytes a
cell, and a line of plain text is its bytes and one span. Its
`Debug` says none of its text, as a line is what a program printed:
a test that needs the text asserts on `text`.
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
taken as two (`GridSize::LEAST_COLUMNS`). `rows_at` says how many rows a
line is at a width with none made, counted a span at a time.
A `Scrollback` (`scrollback.rs`) is the store: lines oldest
first. `keep` takes rows a screen gave up and joins them on,
the first onto the last line where that one is open.
It holds a budget of lines, which `set_budget` changes, and past it the
oldest go, said once at debug. With a budget of none
it keeps nothing: no line, and
no open part of a line still being written, so what comes of
that line later is joined onto nothing and is not kept either.
A line kept has a number: how many lines were kept before it,
counted since the store was made, those since gone among them.
So a line's number outlives the budget, and outlives a `wipe`:
it is the number of the lines gone and the line's place among
those still kept, and none is stored with a line.
It has a floor: `floor_here` puts it after the last line, and the lines
under it are kept and are not where a view rests, which is what a
program's clear of its screen asks.
`wipe` empties the store and puts the floor at its end;
`wipe_above` leaves the line a place is in, whole, and all under it.
A `Place` (`place.rs`) is a place in the text kept: a line's
number and how many cells into that line, and nothing else. It
has no part of a row and no `f32` in it, so two are equal or
one is before the other (`Eq`, `Ord`, an earlier line first and
in one line the fewer cells in): a block's start, a selection's
end and a search hit will each be one. Cells into its line, and
not a row of it, so it is in the same text at any width: at a
new width it is in the row that holds that cell. It is a value
that is only handed back. Where a view's top is, is a type of
its own, a `ViewTop` (`view_top.rs`): in the row that starts at a
place or in a strip above it, told by its block's id, and how much of
that is off the view's top.
A `Column` (`column.rs`; `Scrollback::column` makes one; the
name is a stand-in until Matt chooses) is all
there is to scroll through at a width, top first: every line
kept, under the floor or not, wrapped at that width, and under
them rows it is handed as they are, which are the rows that
have not left the screen yet. Those rows have places too, each
the place it will have once kept. So a place is the same place
before a lift and after, but only while the rows not yet lifted
leave the screen by its top as they are: a program that inserts or
deletes lines, scrolls a region or erases changes which line
each of them is. For scrolling that is harmless, a view a few
rows off; whoever holds a selection looks at its text again.
A `Selection` (`selection.rs`) is from one place to another, by characters,
words or lines. `Column::selected` gives the text it takes as places, `text`
that text, a line for each line, and `InView::taken` the columns to mark.
A `Strip` (`strip.rs`) is room above each prompt, so many rows
and a part of one tall (`Column::with_strips`; none until it is
asked). A prompt starts a line, so a strip stands above a line's
first row and is found by that line's number: it is stored nowhere.
It is told by the prompt's block, the same before its command starts,
while it runs and after. Where a prompt's first line has gone it stands
above what is left of the prompt and its command, if they began over
the floor; and two may stand one on the other.
What a column is made of, and the places in it, is `chunks.rs`; how
tall that is, and so every question about a view, is `column.rs`.
`on_the_foot` has what is over the floor stand on the foot of a view it does
not fill: the rest is a `Blank` over it, room as a strip is.
`in_view` gives what a view of any height shows from its top (`InView`): rows,
which of them are a prompt's, strips, the blank, and which a row of those
handed in is, for a cursor.
`moved` gives the view's top so many rows from another, or none
where it stays: no further up than the column's top, nor down than
the top of the last thing in it. `rest` is where a view rests, and the
one place that says so: its foot at the column's foot, but no
further up than the floor. A top whose line went past the budget is
at the column's top.
Nothing counts every line, and a line is wrapped only to be
shown. A place's line is found by its number, and its row of that
line is counted, a span at a time as `rows_at` counts (`wrap.rs`:
`row_of` and `start_of`, each held to what `wrap` makes by a test at
that file's foot). A move walks only the lines it crosses, counted and
not wrapped. So a scroll, and the look at a scrolled view after each
feed, wrap nothing; a frame wraps what it shows, each line once. One cost is left: a line
is wrapped whole, so one very long line in view is wrapped in
full, once a frame, for the rows of it that show.
`Scrollback`'s `Debug` says
how many lines and none of them, as a line is what a program
printed. (The floor is the design's, and that scrolling
reaches under it.)
What is lost on the way: a cell holds one character, so an
accent that combines with a letter and a link are not in a
lifted row, and do not reach the lines kept until a cell holds
them (the design's, restated).
Its public tests are `tests/flux_blocks_tests/`. Those at the foot of
`column.rs` count the lines wrapped of a hundred thousand kept, and the
one at the foot of `wrap.rs` holds its two counts to `wrap`.
