# flux-screenbuffer

The screen a program can reach, fed bytes:
the grid it writes on, the modes it sets and the alternate screen
behind it. The only crate that names `alacritty_terminal`, and no
type of that library or of its parser is in the public API. The
parser, `vte`, is reached as the library hands it on
(`alacritty_terminal::vte`) and is named in no manifest. It is
pure: it reads no clock, file or environment and starts no
thread, so the same bytes give the same screen. It uses neither
the library's `tty` nor its event loop. Of Flux's crates it names
only `flux-cells` and `flux-math`. There is no trait over it: it
is a value, and a test feeds a real one.
`TERM` and `COLORTERM` (`constants.rs`) are what a program on
this screen is to be told the terminal is, `xterm-256color` and
`truecolor`, the old Flux's. They are written once, here, beside
what answers a program that asks what the terminal is, so the
two cannot come to disagree. `flux-terminal` and
`flux-shellsession` hand them on, so whoever starts a shell
names neither this crate nor the library.
A `ScreenBuffer` is made at a `GridSize` and told a new one
(`resize`, which gives back the rows the new size moved past
the bound on what is kept, below); it gives its size, its rows
(`rows`: a `flux-cells`
`Row` for each row of the screen in front, top first, each as far
as its last cell that is not blank, `Row::trimmed`, but for a
row whose line goes on in the next, which is whole and says so,
`wrapping`. That a wrapped row is handed out untrimmed, and so
that a `PaneFrame` now holds such rows of the screen, blanks
and all, is Claude's, not yet read by Matt: nothing drawn
changes, as a blank draws nothing) and which
`Screen` is in front (`in_front`: `Main` or `Alternate`). A size under the
library's least is held at two columns and one row (`size.rs`),
and `size` says the size the screen really took: whoever tells a
PTY its size must tell it that one.
`cursor` says where the cursor of the screen in front is, a
`flux-cells` `Cursor` (`cursor.rs`): the cell the next character
goes in, by column and row of the screen; whether the program
shows it (`CSI ? 25 h` and `l`); and the shape it asked for
(`CSI n SP q`: 1 and 2 a block, 3 and 4 an underline, 5 and 6 a
bar), or none. The place is the library's own. After a character
in the last column it is still the last column: the library
wraps only when the next character comes, and the cursor is
never past the screen's edge. Each screen has its own place, and
leaving the alternate one puts the main screen's back; hidden or
shown and the shape are one for both. `CSI 0 SP q` and a full
reset take the asking back. The library does not say whether a
program asked: it gives the shape of its own settings where none
did. So it is handed a shape no sequence can set as that default
(`SHAPE_NOT_ASKED` in `constants.rs`, its hollow block), and
that shape read back is "none asked for". Two things besides a
shape's sequence would else read as an asking, and tests hold
that they do not: turning blinking on or off (`CSI ? 12 h`, `l`)
and asking whether it is on. Whether a shape blinks is not
read: a blinking shape is its steady one. A place on no screen,
or the library's word for a hidden cursor as a shape, is an
error in the log, and the cursor is taken as at 0 or as asking
for none. Each is said once a screen (`NoSuchCursor`), as a
color no program can ask for is, and by the one guard
(`said_once.rs`, `SaidOnce`): the cursor is read at every
frame, as the rows are.
`modes` says what a program has asked for that outlasts the
bytes that asked (`Modes`, `modes.rs`, the screen's own type),
each read from the library's own mode bits: `app_cursor`, the
cursor-key mode (DECCKM, `CSI ? 1 h` and `l`); `in_front`, the
screen in front; `mouse_reports`, whether it asked to be told of
the mouse in any of the three ways (`CSI ? 1000 h`, `1002`,
`1003`: how a report is written, `1006`, asks for none); and
`alternate_scroll`, the wheel as arrows on the alternate screen
(`CSI ? 1007 h` and `l`); `bracketed_paste`, marks round a paste
(`CSI ? 2004 h` and `l`); and `focus_reports`, to be told of the
keyboard gained and lost (`CSI ? 1004 h` and `l`). The wheel as
arrows is on where no program
said: it is the library's default (`TermMode::default`), and
xterm's is off. The recorded vim asks for the last two while it
shows, and takes them back as it leaves. `Modes::default()` is what a new screen has. Each
mode is said for both screens, and a full reset takes them
back. The Kitty
keyboard protocol is off (the library's `kitty_keyboard`): a
program that pushes flags changes nothing, and one that asks
(`CSI ? u`) gets no answer, so it takes the terminal as having
none. It is not one switch to turn on: the library keeps every
set of flags pushed, and at the 4,096th push it panics (seen: a
test with the switch on). The step that turns it on (T6c) must
hold a program to fewer, as the old Flux did (32, counted for
each screen by its own parser, the pushes past that popped), add
the three flags to `Modes`, and tell of each answer.
Bytes come in one way, `feed`, which gives a `Feed` (`feed.rs`):
a stepper that holds the screen for as long as it lives. Each
`step` feeds the screen up to and including the last byte of the
next thing that happens in the bytes, and no further, and gives
that thing (`Happened`); until the step after, `Feed::screen` is
the screen as it was at that byte. Nothing else can read the
screen or feed it while a `Feed` lives, which the borrow checker
holds, so nobody is told of a thing with the screen behind it or
ahead of it. The things one sequence holds (a clear and a switch
in one set of modes) are told one after another with the screen
at that sequence's last byte. Whoever is told can read the screen
at a thing, and can lift the rows that have left its top
(`Feed::lift`, below) or, at a mark, those still on it, and no
more: it cannot stop there, as
nothing gives the bytes not yet fed. It is a stepper and not a
function called back so that the one who is told is the one who
lifts, between two steps, with the screen in its hands. The feed
also stops where no thing happened, to say that rows wait
(`Happened::RowsWait`, below). A `Feed` let go before its end still feeds every byte,
and says so as an error in the log: what happened in them was
told to nobody.
Two parsers read the same bytes. Flux's own (`finder.rs`, the
parser with Flux's `Perform`) reads first and stops at the last
byte of the first sequence it finds something in; the library is
then fed that far; then what was found is told (`tell.rs`), the
screen's answers first. Both parsers keep their place from one
feed to the next, so bytes split anywhere tell the same things
with the same screens as bytes fed whole. The library drops every
OSC it has no use for, a shell's marks among them, and says
nothing of a clear or a batch: that is why Flux reads them
itself. Each rule of the finder is the library's own, read from
its source, as what is found must be what the library then does.
What happens (`happened.rs`, shown in the log by kind and length
and never by its bytes):
`Osc`, every OSC, with nothing read into it and whether or not
the library knows it: its payload, and how it was ended (`OscEnd`:
`Bell` or `St`), as an answer made from one ends as the question
did. The payload is what the parser gives, its parts joined by
the `;` it took out (`OSC_BETWEEN_PARTS`, public, so whoever
takes a payload apart splits it by what it was joined by, as
`flux-terminal` does), and that is not always the bytes as sent. A
control character inside an OSC is left out (a line feed or a
tab in a title); a delete is kept. An OSC cut short by a cancel,
a substitute or an escape that begins something else is told as
if it were whole, ended by `St`: the parser says only whether a
bell ended it. An OSC ended by ST is told at the escape of
`ESC \`. The parser keeps 16 parts of one and drops what follows
with no word, so an OSC that comes with 16 parts or more is told
as `OscNotWhole` (`TooManyParts`) and not told cut short, and
one past 2 MiB is `OscNotWhole` (`TooLong`). That bound is on
what is told: built as an app the parser itself keeps an OSC of
any length (its 1024-byte bound is for builds without `std`),
which a later step must bound.
`Cleared`: `Screen` at an erase of the whole screen (`CSI 2 J`)
and at the 132-column mode set or reset (`CSI ? 3 h`, `l`), which
the library answers by clearing; `Scrollback` at `CSI 3 J`. An
erase of part of the screen is no clear.
`Reset` at `ESC c`, after a `Switched` to the main screen if the
alternate one was in front.
`Switched`, only when the screen in front changed: the library
knows mode 1049 and neither 47 nor 1047, which it ignores, so
those two switch nothing and tell nothing (a test holds it to
that).
`Batch`, `Began` and `Ended`, at mode 2026 set and reset. The
library knows no DCS form of it. Its parser would hold a batch's
bytes back itself, on a timer that reads the clock; it is handed
a timer that is never pending (`never_holds.rs`), so every byte
reaches the screen as it is fed. The hold is not built: it is
for whoever is told.
`Replied`: what the screen answers the program, as bytes, in
order, none dropped, and written nowhere by this crate. An
answer is one of the things told, in its place among them, and
not kept in a list of its own: a color question is answered
from its OSC by whoever is told (`flux-terminal`), and that
answer must leave in order with the screen's own. The
library hands its answers to a listener (`listener.rs`, which
names every event the library can send), and the feed stops at
each sequence the library may answer (what the terminal is, a
status, the cursor's place, a mode's state, the screen's size in
cells), so an answer is told with the screen at its question. An
answer found at any other stop is still told, with a warning. A
question about a color is answered by nothing here, as the
screen holds no colors. The library sends its own word of one
to the listener (`ColorRequest`), which leaves it, on purpose:
the question is told as its OSC, as any OSC is, and whoever is
told answers from that, so an answer from the screen too would
be a second one. A question about the size in pixels is not
answered yet: the screen is not handed a cell's pixels.
`RowsWait`: no byte's doing, and the one thing told that is not
in the bytes. It says that rows above the main screen go, the
oldest first, unless they are lifted now, before the next step
(below, the rows kept). It falls where the room runs out, which
turns on how the bytes were split, so bytes split anywhere tell
the same things in the same order, this one left out. (That it
is told as a `Happened`, though no byte made it, is Claude's,
not yet read by Matt: the feed's one stepper then says all
there is to act on, and the terminal's switch has an arm for
it that the compiler asks for.)
A wide character is in its first cell with a blank in its
second, so a cell's place in its row is its column. Each cell
says which it is (`flux-cells`' `CellKind`, from the library's
flags: `KINDS` in `constants.rs`): the character's cell, the
blank after it, or the blank the library leaves at a row's edge
where a wide character did not fit. The library puts that last
one in and takes it out as it wraps a line again. The blank
after a wide character that ends its line stays with it, on a
colored background and on the default one (`Row::trimmed`). A
row says whether its line goes
on in the next (`rows.rs`, `wraps`): the library says so in the
row's last cell, and reads it nowhere else when it wraps the
lines again, so what a row says is what the library then does.
It wraps only when the next character comes, so a row just
filled does not wrap yet. A mark that
combines with a letter is not in the row yet: a `Cell` holds one
character.
A cell has the colors and the marks the library's cell has
(`style.rs`), each as the program asked: its foreground and its
background (the library's `Foreground` and `Background` are
`Default`; each of its sixteen names is the `Indexed` color of
that number, as a number is; three bytes are `Rgb`), and its
marks from the library's flags (`MARKS` in `constants.rs`, a
flag against a `flux-cells` `Mark`). The library reads a color
written with colons as it reads one with semicolons
(`38:2:r:g:b`, `38:2::r:g:b`, `38:5:n`). Its other names for a
color (the cursor's, a dim one of each) are for whoever draws
its cells, and no sequence puts one in a cell: one found there
is an error in the log, and the cell is in the default color.
It is said once a screen, by the first such cell (`Unasked`, a
`Once` the screen holds): the rows are read at every frame, and
a line for each cell each time would be thousands a frame.
Where the library's cell and Flux's meet, here, the library's
is imported as `LibraryCell`.
The library's erase leaves blank cells with the background a
program has set and nothing else of its style (its
`Cell::reset`), so a bar erased to the screen's edge is cells
that are not blank, and its row runs to the edge. A tab's cell
is a blank that keeps its colors. Underlines, a line through
and a link are left in the library's cell. The colors are the
program's words only: a program that sets the palette itself
(OSC 4, 10, 11) is told as any OSC is and changes nothing, as
the sixteen and the default colors are the theme's. One that
then asks what a color is is answered the theme's, which is
what is drawn (`flux-terminal`).
The main screen keeps the rows that leave its top, up to 2,000
of them (`HISTORY_ROWS`, the library's history). Nothing scrolls
to them: `rows` gives the screen's own rows and never one kept
above it. What they are turns on who holds the screen. Where
nobody lifts, they are kept so that a screen made larger shows
them again, as a plain terminal does. Where a caller lifts
(below), they are the rows that wait to be lifted, and the bound
is how many can wait. `flux-terminal` lifts, so in a pane they
are the second. The bound is what a new size can take
back, and has nothing to do with `[scrollback] lines`, which is
how many lines the terminal keeps of what it lifted: a screen
of 100 rows by 400 columns,
every row full, is 2,000 rows in a pane 20 columns wide. The
library makes the rows as they leave and not before, a thousand
at a time, so a bound under a thousand would save nothing. A
row is 32 bytes and 24 more for each column: with all 2,000
kept, 3.9 MB for a pane of 80 columns and 24 MB for one of 500.
Past the bound the oldest row goes: with no word where nobody
lifts, and never before whoever lifts was told.
`lift` (`lift.rs`; `ScreenBuffer::lift`, and `Feed::lift` inside
a feed) takes the rows above the main screen out of the library
and gives them, oldest first, as `flux-cells` `Row`s, with their
cells, colors, marks and kinds. To lift is to move: the library
holds none of them after, no row is in two stores, and a larger
screen shows nothing of what was lifted. So both lifts are
`#[must_use]`: a result dropped is rows in no store. Every row
given is older than the thing told last and newer than every
row given before.
`above` reads the rows that wait and takes none: the newest of
them, as many as asked for at most, oldest first, as a lift
would give them. After a lift they are the start of the line
that goes on onto the screen, and whoever draws lines above the
screen draws these between the two. None with the alternate
screen in front.
What a caller is given, by a lift or by a new size (below), is
this and no more. The rows come oldest first. Every line given
is whole but, it may be, the last: its last row then says that
it wraps, and the rest of that line comes with a later lift or
a later new size. So whoever joins rows into lines always holds
one line not yet ended. A line is given open in two cases. In a
feed, a line with 1,000 rows or more above the screen
(`LINE_ROWS_HELD`, half the bound) is given a thousand rows at
a time, counted off from its first row, so what is given of it
does not turn on when the lift was asked for, and bytes split
anywhere give the same rows. And a new size gives whatever it
moved past the bound, at the width of that moment and cut where
the bound fell: so the pieces of one line may be of two widths,
each row as wide as it says. Short of those two, the rows of a
line that goes on onto the screen stay, so that the library
wraps that line again with the screen at a new width, and a
taller screen takes them back. (That a line is ever given open
is the design's, `shell-design.md`, restated here; that it is
cut at half the bound is Claude's. Neither is read by Matt
yet.)
Nothing is lifted while the alternate screen is in front: it
keeps no row, and the main screen's wait behind it until it is
back. `CSI 3 J` and a full reset empty the rows that wait,
lifted or not, as a program asked for that: it is told after,
as any clear is.
At a shell's mark rows are taken that are still on the screen
(`on_screen.rs`), by two verbs that only a `Feed` has, as a mark
is acted on at its own byte. Both give the rows that wait, all of
them, and then the screen's own from its first, as a lift gives
them. `lift_above_cursor`, for a command's start, takes the rows
above the cursor's: that row becomes the first, with what is on
it and under it, and the cursor keeps its column. `lift_all`,
for a command's end, takes them down to the lower of the
cursor's row and the last with anything on it, and leaves the
screen empty with the cursor at its top left. A cursor at the
first column of an empty row is where the next thing goes, and
that row is not given. Both give none (`None`, and not an empty
list) with the alternate screen in front, and touch neither
screen. Nothing calls them yet but tests.
The mark is a line's end: the last row given never says it
wraps, and is trimmed, though its line went on onto the
cursor's row, which now begins a line. A line an earlier lift
gave open may have no row left to give: whoever holds it ends
it at the mark all the same.
What the program set is as it was: modes, origin mode, scroll
region, colors, tab stops, the cursor's shape. The cursor is at
the screen's first row though that be outside the region: line
feeds then go down to the region's foot before it scrolls. A wrap
still owed goes with the cursor's row where that stays, and is
gone where it was taken. A saved cursor (`ESC 7`) stays on its
row, and where that was taken is held at the first row in its
column, owing no wrap. A program that asked where its cursor is
before a mark, and goes there by number after it, is off by the
rows taken.
Nothing taken is left in the library, `lost` and the bound are as
they were, and the rows that come in at the foot are plain blanks
whatever colors are set. How is said in `on_screen.rs`, with a
fault of the library's that a program's own erase still meets: a
row blanked in a color and then made wider keeps it. (The two
verbs, their names, `None`, what becomes
of a saved cursor and of a wrap, and which row is not given are
Claude's, not yet read by Matt.)
The library has no verb that takes its oldest rows. They are
read through its grid, a row above the screen being the grid
at a line under nought, each read a sum and a turn round a ring.
They are taken out by the bound: told a lower one, the history
lets go of its oldest rows down to it (`Grid::update_history`,
which is how the library itself empties the history), so the
bound is told the rows that stay, and then what it was. That is
a count changed, and rows freed only once more than a thousand
lie unused. The bound has one owner, `bound.rs` (`Bound`):
whether it is in its place or out of the library's way, the
library's settings it is a part of, and the one way the library
is told of it, `Term::set_options`, which reaches the main
screen's grid whichever screen is in front, as the grid's own
`update_history` does not. The lift, a new size and the feed
all ask it, and nothing else tells the library a bound. Out of
the way it is `NO_BOUND`, two to the thirtieth rows: more than
a machine holds, and a number the library's arithmetic keeps,
which makes an `i32` of how many rows are kept. What a lift
costs is the copy of each cell: all 2,000 rows at 80 columns
take about 13 ms in a build for tests and about 1 ms in an
optimized one (the `lift_time` example prints it; no test reads
a clock).
So that no row goes past the bound before whoever lifts was
told, the feed shows the library no more bytes at once than
there is room for the rows they could move, and where there is
not room it first says that rows wait (`room.rs` is the rule).
One byte moves one row off the top at most: a line feed does,
and a character that wraps, which wraps once. Four sequences
move more rows than they have bytes, and Flux's parser finds
them (`Found::MayPush`, with a `Pushes`, the finder's word for
what the sequence says; what that comes to in rows on a screen
of a size is `room.rs`' to say, `most`): `CSI n S` and `CSI n M`, n rows and no
more than the screen has; `CSI 2 J`, the screen's rows; and
`CSI n b`, which types the last character again n times, a row
for every half a row's columns of them, as wide characters fill
a row with half as many. Such a sequence moves its rows at its
last byte, which is shown by itself. The rule, with W rows
waiting and so room for 2,000 less W: what can move no more
rows than there is room for is shown. Else, where W is 1,000
or more, rows are said to wait: a lift then takes some. Else a
lift may take none, as all that wait may be rows of the one
line that goes on, and to ask would be to ask for ever: of
plain bytes as many are shown as there is room for, which is
over a thousand, and a sequence that may move more rows than
that is shown with the bound out of its way, and rows are said
to wait straight after it. Whoever lifts each time it is told
loses no row, whatever the bytes and however they are split.
Whoever is told and does not lift is told once a feed, and is
then shown the rest as it always was: the oldest rows go past
the bound, and its screen is the one it always had. They go
with the bound out of the way and put back after each piece
shown (`Next::ShowAndLose`), so that the screen can count them:
`lost` says how many rows have gone past the bound unlifted
since the screen was made. For whoever never lifts that is
every row past the bound, as it always was. For whoever lifts
each time it is told it is none, and the terminal says a count
that is not none as an error (`flux-terminal`). The rows a new
size gives back are not counted: they were given. The rule
takes the most a byte could do, so rows are often said to wait
with room still left.
A new size moves rows too, with no feed to stop and nobody to
tell first. So `resize` has the bound out of the library's way
while it works, and gives back the rows the new size moved
past it, oldest first, taken out of the screen as a lift takes
them: it is `#[must_use]`, as those rows are then in no store
but the caller's. Whoever drops them has the screen it always
had, as the library dropped those rows itself. `flux-terminal`
keeps them. They are whatever went
past the bound, so the last may be a row of a line whose rest
still waits above the screen (above, what a caller is given).
Whoever lifts does so after each new size too, for the whole
lines the new size left waiting. New rows and new columns are
told one after the other, the rows first, as the library does
them, and the rows past the bound are taken out between the
two: so the lines above the screen are wrapped from where they
always were. Nothing is set aside in the screen.
Behind the alternate screen the main one is out of reach: the
library gives the grid in front and no other, so its rows can
be neither given, lifted nor counted there. A new size there
gives back nothing, and the bound stays out of the way until
the main screen is back, when rows are said to wait straight
after the switch; whoever does not lift then is told once more
by the next feed, and has them from the next new size. One
thing follows for whoever never lifts (Claude's, not yet read
by Matt): a main screen made narrower and then wider behind
the alternate one keeps rows the bound would have cut, as
nothing cuts them until it is back in front and a byte is fed.
Its own rows are the same.
One blank row comes of the library's erase where nobody would
look for it: `CSI 2 J` on a screen with nothing on it moves
one blank row off the top where no row is kept above it, and
none where one is. Whoever lifts is given it, and as lifting
empties what is kept, how many such blank rows come of erases
of an empty screen turns on when the lifts were. No written
row turns on that.
The library keeps whatever it moves up from the main screen's
first row, and asks nothing of why. Output goes past the
screen's foot, or past the foot of a scroll region that starts
at the first row (a row that leaves a region that starts lower
is gone). Rows are scrolled up (`CSI S`), or lines deleted
(`CSI M`) with the cursor on the first row. The screen is made
shorter, or narrower. Or the whole screen is erased
(`CSI 2 J`), which the library does by moving its rows, down to
the last with anything on it, off the top: what was erased is
kept, and a taller screen shows it again. `clear` on a Mac
writes `CSI 3 J`, `CSI H` and then `CSI 2 J` for
`xterm-256color` (its `/usr/bin/clear` was run and its bytes
read; the terminfo entry's `clear` is the last two and its `E3`
the first), so the rows above the screen are emptied and then
the screen's own are kept: after `clear`, a taller screen shows
the last screenful again. The column mode's clear blanks the
rows where they are and keeps none. `CSI 3 J` empties the rows
kept, and so does a full reset: a taller screen then shows
nothing old. With the alternate screen in front `CSI 3 J`
empties nothing, though it is told as `Cleared::Scrollback` all
the same: the library empties what the screen in front has
kept, and that one keeps nothing.
`resize` is the library's own, rows first and then columns,
with its bound out of the way and the rows past it given back
(above). What follows is the screen by itself, as where
nobody lifts. In a pane the whole lines above it were lifted:
a taller screen has only the rows that wait to take back, then
empty rows at its foot, and the terminal's frame draws the
lines kept above the screen in their place (`flux-terminal`,
"The frame"), so a pane made smaller and as large again still
shows what it did. A shorter main screen lets rows go off its top
only as far as keeps the cursor's row on it: the rows under the
cursor that no longer fit are cut and are not kept, so with the
cursor near the top they are gone. A taller one takes back as
many kept rows as it gained, the cursor going down with them,
and has blank rows at its foot only once none is left. A
narrower one wraps each line again, the kept ones too, and
makes room at the top: the cursor's row stays where it was on
the screen. A wider one joins the lines again, and kept rows
come back down. So a main screen made smaller and then as large
as it was shows what it did, a prompt after `ls` or a command
half typed. One case does not, and it is the library's: its
cursor never goes above the screen's first row, so a wrapped
line whose last row is the screen's first, with the cursor on
it, is joined on a wider screen into the row above the screen.
The line is kept, the screen shows a blank row where it was,
and it is seen again once the screen is taller.
The alternate screen keeps no row: one that leaves its top is
gone, a narrower one is cut and not wrapped, and an erase blanks
it where it is. The main screen behind it is told each new size
and wrapped as it is in front, and keeps its rows.
The library logs what it is fed, at debug and at trace, under
its own targets (`alacritty_terminal`, `vte`): a title, a link,
and each OSC it has no use for. A test holds Flux's own lines to
hold no byte fed and the library's to those targets, which the
log writes only as warnings and errors (below, "Logging").
Its public tests are `tests/flux_screenbuffer_tests/`, a file
for each subject, with `tests/tapes/vim-80x24.bin`: a real vim
recorded with the system's `script` (`vim.rs` says how), 2,277
bytes with no path, user or host name in them. `history.rs` is
the rows kept where nobody lifts: a test for each way a row
leaves and each way it comes back or does not. `wraps.rs` is
which rows say they wrap, at each new width too, what each
cell of a wide character is, and that a row ending in one has
both its cells in any color. `lift.rs` is the lift: each way a
row leaves, lifted once with its cells as written, its kinds
and whether it wraps; that a lift takes the oldest rows and
leaves the rest, which a taller screen then shows; a wrapped
line, whole and not before; a line past the bound, open; the
alternate screen; what each new size gives back, that the
library holds none of it after, and that whoever drops it has
the rows it always had; and a line cut by a new size in both
dimensions, whole again in what the new size gave and the
lifts after it. `lift_at_mark.rs` is the two lifts at a mark:
each at its edges, and all the program set.
`lift_at_mark_and_waiting.rs` is the same two with thousands of
rows waiting: none lost, and each given once and in order.
`draws_in_place.rs` is programs that do (a bar, a menu, a
prompt), which show the same with the rows above them taken.
`lift_at_mark_generated.rs` cuts made-up
programs at random, with new sizes, and holds what is given and
what stays to a second screen never lifted from, which is
brought to the same place by a program's sequences alone; and
holds each character written to be in one place and in order.
It pins a fault of the library's too: a narrower screen may
put the cursor on the last character of a line with a wide one
in it, and not after it. `above.rs` is the rows that wait, read and not
taken, and the count of rows lost: every row past the bound
where nobody lifts, none where a caller lifts when told, and
none for what a new size gave. `rows_wait.rs` is that no row is lost to
whoever lifts when told: a made-up program writes numbered
lines, scrolls, deletes, erases and repeats, at three sizes,
fed whole and split by dice with a fixed seed, and what comes
out is held, row for row and the blank ones too, to what comes
out of the same bytes fed one at a time with a lift after
each, which turns on no rule of the feed's; a second program
writes anything at all (tabs, reverse line feeds, lines
inserted, regions, origin mode, the column mode, the alternate
screen) and is held to the same; the rule's edge, one row more
than there is room for, is come to on purpose; rows come
before the same things however the bytes are split; and
whoever never lifts has the screen of one who does
(`lifting.rs` is what the three share, among it the count that
fails a feed which says rows wait for ever, where the test
would else never end).
`colors.rs` is a cell's style: each way
a program asks for a color or a mark, each reset, and what an
erase leaves. `cursor.rs` is the cursor: its place after text,
after each move, at the right edge after a full row, on each
screen and after each new size; hidden and shown; each shape
asked for and each way the asking is taken back. The few at
the foot of `feed.rs`, `room.rs` (the rule as a table, its
edge a row either side),
`tell.rs`, `listener.rs`, `cursor.rs` and `screen_buffer.rs` are
of what is not public: a count no parser gives, an answer at a
stop that asked for none, the listener's two should-not-happens,
the cursor's two, and that a second reading of such a cursor
adds no line,
that as many rows are kept as the bound says, after a new size
too, that the rows a new size left past it behind the
alternate screen stay until the main one is back and then go
at the next byte where nobody lifts, and a color no
program can ask for, put in a cell by hand: that it is the
default color and an error in the log, and that a second such
cell and a second reading of the rows add no line.
