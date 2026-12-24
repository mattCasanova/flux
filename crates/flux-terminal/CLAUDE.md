# flux-terminal

One pane's shell with no thread and no lock:
what whoever runs a shell wraps, and what a test holds bare. A
`Terminal` holds its `Output` (`output.rs`), which is a
`ScreenBuffer` and a `flux-blocks` `Scrollback`, the lines it
keeps of what has left its screen (below, "The lines kept"),
a `flux-palette` `Palette`, and what reads its shell's marks,
where it sends any (below, "The marks");
blocks join them as their step comes. It is
made at a size and with a `TerminalSetup` (`setup.rs`), what a
terminal is made with, one value with private fields: the
palette, how many lines it keeps, and the nonce its shell signs
its marks with, if it signs any. A setup is made by
`TerminalSetup::new`, which takes the palette, as there is no
terminal without colors, and has the rest as the settings have
it where their file says nothing (10,000 lines,
`SCROLLBACK_LINES` in `constants.rs`, which a test of the
engine holds to the default settings); `with_scrollback_lines`
gives it back with another count, and `with_nonce` with a nonce,
as a `TerminalStyle` is changed. So what a terminal comes to be made with later is a
field and a method there, and whoever starts a shell hands on
the one thing. (The value and its name, a stand-in, are
Claude's, not yet read by Matt.) A terminal is told a new size
(`resize`), says the size its screen really took (`size`, the
one a PTY is to be told), is fed bytes (`feed`) and gives a
`flux-paneframe` `Latest` (`latest`). `feed` steps the screen's
`Feed` and acts on each thing that happens, the screen then at
that thing's byte (`feed.rs`): the one place that can, so no
list of what happened is handed up, and no type of the screen's
is in its public face. Its switch names every kind of `Happened`
with one call each and no catch-all, so a new kind stops the
build there. Some of those calls do nothing yet, and each says
which step fills it (a switch and a batch at
B2a; a copy at T6d; a title at T9); rows that wait are kept
and a clear moves the floor or wipes (below); an
OSC that did not come whole is said at debug, by its kind. Two
OSCs are read: a question about a color, and a shell's mark
(both below). What
`feed` gives back is only what its caller must do: the bytes the
program is answered, the screen's own and a color's among them,
in the order it asked, to be
written to it. The frame is taken, not read: it is given once
for each change, a feed, a new size or a scroll that moved the
view (below, "The view scrolled"), and a take with none of them
since the last gives none. Each frame carries the screen's
cursor as it then is (`PaneFrame`'s `cursor`), so a feed that
only moves the cursor, hides it or asks for a shape is a change
as any other and gives a frame. A new size is one other than the
size last told, which the terminal keeps, as the screen may
have taken another. Told that one again, the screen is left
alone and no frame is given for it: whoever holds a terminal
may be telling a size for its PTY's sake alone, the same cells
of other pixels, and that must copy no row. A new size the
screen could not take is a frame all the same. The rule is
here, where frames are promised, so the session and every
shell of a test that wraps a terminal live by the one. `end` notes that its shell has ended:
every `latest` from then on says so (`Latest`'s `ended`), and
the end alone is no new frame. Every `latest` also says what
the program has asked for (`Latest`'s `modes`): the screen's
`Modes` turned into `flux-paneframe`'s, every field by name, so
one the screen gains stops the build there.
The lines kept. The terminal lifts the rows that have left its
screen's top and keeps them as lines (`Scrollback::keep`), so
its screen holds above it only the start of the line that goes
on onto it. It lifts in three places: at each `RowsWait`, inside
the feed, as the screen asks; at the end of every feed; and
after every new size, when it first keeps the rows the new size
gave back and then lifts the whole lines it left waiting. So no
row goes past the screen's bound unlifted. One that does is a
should-not-happen: after each feed and each new size the
screen's count is read (`ScreenBuffer::lost`), and
rows lost are an error in the log with how many, once an
episode and not once a feed (`lost.rs`, `Lost`: said at the
first loss, counted while each feed after loses more, and the
rest said when one comes that loses none). No bytes fed through
a terminal's public face lose a row, so that line is tested at
the foot of `lost.rs`, with made-up counts.
That order is held by one owner and by no comment: `Output`
(`output.rs`) holds the screen, the lines kept and the count of
rows lost, in fields private to its file, as the engine's door
holds the state. It changes the screen in two ways only, `feed`
and `resize`, and each ends with the whole lines above the
screen kept, the loss counted and a scrolled view looked at
(its one private function, `settle`); a new size keeps the
rows it gave back first. It holds where the view is scrolled
to besides, changed by `scroll` and `rest`. The
rest is reading: the size, the modes and the frame. A
`Terminal` holds the one value and cannot reach the screen
past it, so it cannot feed and leave rows waiting. The switch
of `feed.rs` is handed the screen and the lines by `Output`
and by nobody else. (The owner and its name, a stand-in, are
Claude's, not yet read by Matt.)
How many lines are kept is `[scrollback] lines`, in the setup
the terminal is made with: none keeps nothing, not the open
part of a line still being written either.
A clear, on the main screen (`cleared` in `feed.rs`; each rule
here is Claude's, not yet read by Matt, where it is not the old
Flux's). A clear of the screen (`Cleared::Screen`) puts the
floor after every line there is, so the pane shows nothing
from before the clear, however tall it is made. There are two.
An erase of the whole screen (`CSI 2 J`) moved its rows off
its top: they are kept first, under the floor with the rest,
so the erased screen is a scroll away. The old Flux
did the same, with its view's floor at the screen's top; it
also kept the block of a command like `clear` in view, which
waits for blocks. The column mode's clear (`CSI ? 3 h`, `l`)
blanked the rows where they were and moved none: there the
floor alone keeps the lines above from being drawn over a
screen their program has just cleared, which the frame's rule
would else do. The old Flux put no floor there. One thing the
floor does not hide, and it is let stand: the rows that wait
above the screen are no line kept, so the start of a line that
went on onto the screen when the column mode cleared it is
still drawn above, where there is room (a test pins it). An
erase of the scrollback (`CSI 3 J`) wipes
the lines kept. The old Flux did not: it held that sequence
back from its screen and wiped nothing, and only its own Cmd+K
wiped. Here a program that asks for its scrollback to go has
it gone, as in a plain terminal, and `clear`, which writes
`CSI 3 J`, `CSI H`, `CSI 2 J`, leaves nothing to scroll to but
the last screenful, under the floor. A full reset (`ESC c`)
wipes too, as the old Flux's did by the library's hand. No
clear told with the alternate screen in front changes anything
kept, as that screen
has nothing above it: it lifts nothing, and what was
kept is as it was once the main screen is back.
The frame (`frame.rs`; that kept lines are drawn above a screen
with room is the design's, `shell-design.md`, and the rule as
it is written here, with the two things that follow from it
and are let stand, is Claude's, not yet read by Matt). A pane
draws a column: the lines kept
since the floor, wrapped at the screen's width; then the rows
that wait above the screen (`ScreenBuffer::above`), the start
of the line that goes on onto it; then the screen, down to the
lower of the cursor's row and the last row with anything on
it. The screen's empty rows under that are the room. Where the
column is taller than the pane, the frame is its last rows;
where it is shorter, it starts at the pane's top. The cursor
is drawn as many rows down as rows are drawn above the screen
(`Cursor::on_row`). So a full screen is the frame, and nothing
kept is read. A screen made taller has empty rows at its foot,
as the library has no rows above to take back, and the frame
shows that many more kept rows above: what was at the pane's
foot stays there, as in a plain terminal. A frame at rest is as
many rows as the screen has, with its cursor; only a view
scrolled to between two rows holds one more (below). With the alternate screen in front the
frame is that screen and no more. A lift costs no frame of its
own: one happens only inside a feed or a new size, which are
changes already, and a frame is made only when one is taken.
A frame with room wraps the kept lines it shows and no others.
The rule is two functions of values, with no screen in them
(`frame.rs`): `room`, the empty rows under the cursor and under
the last row written, counted off by the size's own rows, so
it is a `u16` with no conversion; and `frame`, which is handed
the size, the screen's rows, the cursor and the rows there are
to draw above, and gives the column's foot whatever it is
handed: as many of the rows above as there is room for, the
newest of them. So there is no count that cannot be and
nothing to log, and the tests at the file's foot hand it rows
made by hand. `Output::frame` gathers the values: where there
is no room it asks for no row above, and else for as many as
the room, of the rows that wait first and then of the lines
kept.
What follows from the rule, and is let stand: a program on the
main screen that moves its cursor to the top and erases
downward has room under its cursor, and for as long as it
leaves it so the pane shows kept lines above. And with a very
long line as the newest kept, a frame with room wraps all of
that one line to show its last rows.
The view scrolled (`scrolled.rs`, and `Output`'s `scroll`,
`rest` and `hold_the_view`; each rule is Claude's, not yet read
by Matt, where it is not the design's). All there is to scroll
through is one column (`flux-blocks`' `Column`): every line
kept, under the floor or not, wrapped at the screen's width;
then the rows that wait above the screen; then the screen,
down to the lower of the cursor's row and its last row with
anything on it. A view at rest shows what the frame's rule
says, so its top is the floor where all that is over the floor
fits in the pane, and else as many rows above the column's
foot as the pane has. A view scrolled has its top (a
`flux-blocks` `ViewTop`) at a place above that, and is nothing
else: `Output` holds the top or none, and the test for "above
the rest, else none" is one function (`Under::scrolled_to`),
so there is no view scrolled to its own rest. The rest is so
said twice, by the room in `frame.rs` and by the place in
`Under::rest`, and a comment in `scrolled.rs` names the tests
that hold the two to one: `generated.rs`, and `scrolling.rs`
for the floor.
`Terminal::scroll` moves the view by a `flux-math` `RowsUp`, a
part of a row and all: up as far as the column's first row,
which is the oldest line kept, and no further, and down until
the rest is reached, where it is at rest again. The floor is
no bar: what a program erased is a scroll away (the design's).
`Terminal::rest` puts it back at rest. Each is a change, so
the next `latest` gives a frame, only where the view moved: a
scroll at the top, a scroll down at rest and a rest at rest
give none. Parts of a row that do not add up in an `f32` still
come to rest: a view within a thousandth of a row is at that
row (`flux-math`), so a tenth up three times and three tenths
down is the rest, and follows what is written.
A frame of a scrolled view is the rows from its place, as many
as `PaneFrame::rows_drawn` says, the pane's and one more where
a part of the first is off the top (`scrolled_off`); where the
column ends sooner, empty rows. The cursor is in it only where its row is, on that
row of the frame, so a cursor scrolled out of view is drawn
nowhere.
A scrolled view stays where it is while its program writes:
its place is a line's number and cells into it, so the same
text is at its top after a feed, after rows are kept, and at a
new width, where it is the row that holds that cell. (After
rows are kept, that is so while they left the screen by its
top as they were: `flux-blocks`, above.) New
output does not bring it back. After every feed and new size
it is looked at once: where its place is no longer above the
rest (a taller pane, or what was under it erased) it is at
rest. A place whose line went past the budget is the oldest
row kept. A wipe (`CSI 3 J`, `ESC c`) puts the view at rest,
as what it showed is gone (`Fed`'s `wiped`).
The alternate screen has nothing to scroll through: with it in
front a scroll moves nothing and gives no frame, and the frame
is that screen. The main screen's place is kept behind it,
neither looked at nor moved, and is where the view is once the
main screen is back; `rest` behind it puts it at rest all the
same, and is no change to what is shown.
Where the lines kept are not, row for row, what the library
would have kept had nobody lifted, each case with a test of
its own (`library.rs`). A spacer at the edge of a colored row
is in no color once lifted: written, the library leaves it in
the look of the moment, and wrapped again by `wrap`, as by the
library's own wrap, it is plain. A line written after a taller
size is not filled with its background: the library fills a
row that comes in at the screen's foot, and after a lift a
taller screen has empty rows to write on, so none comes in. A
line that fills its row and ends on a blank is one row where
the screen had two, the second a row of nothing: the screen
trims a row's blanks, and the line has no such row. A cut wide
character that ends its line, brought up by a wider screen to
where one column is left, goes to a row of its own in the library
and is its row's last here. And the
library's own case of a cursor's row joined above the screen's
first row (`flux-screenbuffer`, above): the screen is blank,
and the joined row is kept with the blanks the library padded
it with, what was typed after it a line of its own. And a seam
in a very long line, pinned and not mended (Claude's, not yet
read by Matt). A line with 1,000 rows or more above the screen
is kept in part, open, while it is still being written, and
its rest is still the screen's. Each part is wrapped by its
own keeper: at a new width the part kept ends on a short row,
and the library wraps the rest from its own first column. So
until the rest has left the screen the pane shows one short
row in the middle of the line, with no character lost or
drawn twice. Once the rest has left the screen it is joined
on, and the line is one again and wraps whole.
A program's question about a color is answered here
(`color_question.rs`, its codes in `constants.rs`), from the OSC
as the screen tells it. Four are answered: the default
foreground (`OSC 10 ; ?`), the default background
(`OSC 11 ; ?`), the cursor's color (`OSC 12 ; ?`) and one of the
256 by its number (`OSC 4 ; n ; ?`). The old Flux answered none:
it left the library's event unanswered, and a program went
without. So the form is xterm's, which is also what the library
would have its holder say: the question's OSC with the color in
the place of its `?`, as `rgb:rrrr/gggg/bbbb`, each channel four
hex digits, a byte said twice (ff is `ffff`, 80 is `8080`),
ended as the question was, by a bell or by ST (`OscEnd`). Which
parts of an OSC ask are the library's rules too, read from its
source (`vte/src/ansi.rs`). `OSC 4` holds pairs, a number and
what is asked of it, each read by itself: several are each
answered, in the order written, and a pair that sets a color or
names no number costs the others nothing. A part after the
first of `OSC 10` to `12` is of the next color in xterm's order,
so `10 ; ? ; ?` asks the background too, and is answered both.
One OSC holds seven pairs at most, where xterm answers as many
as are asked: the parser keeps sixteen parts, and an OSC with
that many is one that did not come whole. (That `10 ; ? ; ?`
answers the next color too, and that seven pairs is the most,
are Claude's, not yet read by Matt.)
The colors are the palette's, which the terminal is handed when
it is made: its `foreground`, `background` and `cursor`, and
`Palette::indexed` for a number, the table a cell is drawn by.
A program that has set a color itself (OSC 4, 10, 11 with a
color and no `?`) is still answered the palette's, as that is
what is drawn. (The form, the library's rules for which parts
ask, and that a program that set a color is answered the
theme's are Claude's, not yet read by Matt.) Nothing changes a
terminal's palette: no theme
changes while Flux runs. The step that changes one adds the way
to tell a terminal, here, and with it a session and a shell of
the engine's.
The answer leaves in its place among the screen's own: it is
put with them where its OSC is told, so a program that asks its
cursor's place, a color and then what the terminal is reads
three answers in that order, wherever the bytes are split. A
question is answered once: the library's own event for it is
left unanswered by the screen's listener.
No byte a program wrote is sent back to it, where its shell
would read it as typed, and the shape holds that, not care. A
question is first read into a value that holds which color and
nothing of the OSC (`ColorAsked`: one of the three by name, or
a number read as one from 0 to 255), and the answer is made of
that value and the palette alone. `color_question.rs` gives one
function, `answers`: the payload, how it was ended and the
palette in, and out an `Answer` for each color asked. An
`Answer`'s text is private to that file, so nothing else makes
one. What a feed gives back is gathered by `Answers`
(`answers.rs`), which takes two things and no third: what the
screen answers by itself, and an `Answer`. Only the loop of
`feed` holds it. `osc`, the function in `feed.rs` that is handed
a program's bytes, and where a copy and a title will be read,
is not handed it, and gives back `Answer`s alone. So what a
later step reads of an OSC is told to whoever holds the
terminal as a value of its own, and cannot be put among the
answers by a slip. An OSC that names no color is read no
further than its first part: it is split into parts only where
that part names one, as a title or a copy may be megabytes. The
number answered is the one read, so `4 ; 007 ; ?` is answered
as 7. A part that asks nothing is answered nothing and said at
debug, by its kind alone (`Unanswered`): no `?` in a color's
place, a color to set among them; no number from 0 to 255,
which is digits and nothing else, no sign and no space; numbers
and questions not in pairs; or a part past the cursor's color.
An OSC that names no color Flux has says nothing. Not answered,
and not read: `OSC 13` to `19`, the resets (`OSC 104`, `110`,
`111`, `112`), the light-or-dark report (`CSI ? 996 n`) and
XTGETTCAP. The old Flux answered none of those either. One
thing is the parser's: a question cut short by a cancel, or by
the escape of another sequence, is told as one ended by ST, and
is answered so. (That such a question is answered all the same
is Claude's, not yet read by Matt.)
The marks (`marks.rs`; what is said of each is Claude's, not yet
read by Matt). A terminal made with a nonce has a `MarkReader`,
which `feed.rs` hands each OSC at the OSC's own byte. One
made with none has no reader, so no mark in it is read. The
reader acts on nothing: it gives back what it read (`MarkRead`,
a whole mark, or a broken one's kind), and `feed.rs` acts, as it
does for a clear. A whole mark goes to `marked`, which today says
at debug where the cursor is and the mark, as `flux-marks`'
`Debug` shows it, and does nothing else. A broken one's kind goes
to `mark_broken`, which does nothing yet: a command whose end is
broken is still to be ended. Both are for the step that cuts
blocks (B2a), and what they are handed is not all it needs: it
must take rows that are on the screen, down to the mark, by
`Feed::lift_above_cursor` and `Feed::lift_all`
(`flux-screenbuffer`), and is handed only the screen to read.
The reader says in the log what it could not read: a forged mark
at debug, once a pane, and a broken one of the shell's own as a
warning, once a pane for each kind and fault, as a fault of the
script comes back at every prompt. At a shell's end (`end`) it
says at debug that a shell given a nonce never sent a mark, as
where an `/etc/zshenv` sets `ZDOTDIR`; a pane closed by hand is
dropped before that end, and nothing is said.
Of Flux's crates it names
`flux-screenbuffer`, `flux-blocks`, `flux-cells`, `flux-marks`,
`flux-paneframe`, `flux-palette`,
`flux-color` and `flux-math` (and
`flux-testlog` for its tests), and a test keeps
it from naming the window, the GPU, the views, the engine, a
theme or the
library. Its public tests are `tests/flux_terminal_tests/`, a
file for each subject: `terminal.rs`, that test among them, and
`colors.rs`, with a made-up palette whose colors differ in
every channel: each question and its answer's exact bytes, both
endings, each of the 256 against the palette, each kind of part
that asks nothing with what is said of it, that nothing a
program wrote is sent back in an answer, the order among the
screen's own
answers with the bytes split at every place and fed one at a
time, and that a question is answered once. `marks.rs` reads each
mark by the line it logs, which says where the cursor was: whole,
split at every place and a byte at a time; forged, broken and not
signed; with no nonce; among questions about colors; and that no
line of Flux's holds a nonce, a typed line or a folder.
`scrollback.rs` is
the lines kept and the frame: a full screen alone, a taller
pane with kept lines above and the cursor as far down, a line
wrapped at a narrower width and whole again at the first, the
rows that wait drawn above, each clear and the reset (the
column mode's with a taller pane after it, and the start of a
line it cleared the rest of), the
alternate screen, a flood: 64 KiB of numbered lines in one
feed, which loses no line while the budget holds them and
keeps exactly the budget's last lines past it, and a budget of
none, which keeps no line and no part of a line of a thousand
rows still being written. `scrolling.rs` is the view scrolled:
up by rows and by a part of one, with the row more; both ends;
a scroll that moves nothing, which gives no frame; a view that
stays while lines are written under it, and `rest`; tenths,
thirds and a trackpad's seventeenths of a row, up and back to
rest; under the
floor; each wipe; a new width, a taller pane and the budget;
the rows that wait; the alternate screen, and a rest behind
it; and the modes at each take. `generated.rs`
is the proof that the lines kept are the rows a terminal that
kept its own would show: with dice of 300 fixed seeds a program
writes text, wide characters, tabs, looks and long lines, and
between its writes the screen changes width and height; a
second screen, fed the same and never lifted from, is at the
end made tall enough for all of it, and the terminal's frame
is held to it row for row, cursor and all, with the frame
before that held to be the column's foot. The same run scrolls
too, with dice of its own so the bytes written are the same:
at half its steps the view is scrolled to a place a quarter
row at a time, and after every write and every new size the
frame is held to the second screen's rows from that place,
made tall enough: the same rows, the same part off the top,
and the cursor where its row is in view. The 300 are run once
more with wide characters cut among what is written. It leaves
out five things, each the library's and each pinned in
`library.rs` (above): a wide character in a color, a background
set, a line ended on a blank, a cut character that ends its line
(a wider library may leave it on a row of its own), and a new
size that would join the cursor's row above the screen's first.
It writes no line of a
thousand rows, so the seam is `library.rs`' alone: the short
row while the line's rest is on the screen, and the line whole
once it has left. The few at the foot of `frame.rs` are the
frame's rule on rows made by hand, and those at the foot of
`lost.rs` the line that says rows were lost.
