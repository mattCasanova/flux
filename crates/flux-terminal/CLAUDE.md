# flux-terminal

One pane's shell with no thread and no lock:
what whoever runs a shell wraps, and what a test holds bare. A
`Terminal` holds its `Output` (`output.rs`), which is a
`ScreenBuffer` and a `flux-blocks` `Scrollback`, the lines it
keeps of what has left its screen (below, "The lines kept"),
a `flux-palette` `Palette`, and what reads its shell's marks,
and cuts what is kept into blocks by them, where it sends any
(below, "The marks"). It is made at a size and with a `TerminalSetup`
(`setup.rs`), what a terminal is made with, one value with private
fields: the palette, how many lines it keeps, and the nonce its shell
signs its marks with, if it signs any. A setup is made by
`TerminalSetup::new`, which takes the palette, as there is no terminal
without colors, and has the rest as the settings have it where their
file says nothing (10,000 lines, `SCROLLBACK_LINES` in `constants.rs`,
which a test of the engine holds to the default settings);
`with_scrollback_lines` gives it back with another count, and
`with_nonce` with a nonce, as a `TerminalStyle` is changed. So what a
terminal comes to be made with later is a field and a method there,
and whoever starts a shell hands on the one thing. (The value and its
name, a stand-in, are Claude's, not yet read by Matt.) Its pane's
heights (`flux-math`'s `PaneHeights`) come with the size, at the making
(`in_pane`) as at each new one (`resize_in_pane`). A terminal is told a
new size (`resize`), says the size its screen really took (`size`, the
one a PTY is to be told), is fed bytes (`feed`) and gives a
`flux-paneframe` `Latest` (`latest`). `feed` steps the screen's
`Feed` and acts on each thing that happens, the screen then at
that thing's byte (`feed.rs`): the one place that can, so no
list of what happened is handed up, and no type of the screen's
is in its public face. Its switch names every kind of `Happened`
with one call each and no catch-all, so a new kind stops the
build there. Some of those calls do nothing yet, and each says which step fills it (a
copy at T6d); rows that wait are kept and a clear moves the floor or
wipes (below); an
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
of other pixels, and that must copy no row. New heights give one where
they move what is shown. A new size the screen could not take is a
frame all the same. The rule is here, where frames are promised, so
the session and every shell of a test that wraps a terminal live by
the one. `end` notes that its shell has ended:
every `latest` from then on says so (`Latest`'s `ended`), and
the end alone is no new frame. Every `latest` also gives the facts
(below), and says what the program has asked for (`Latest`'s `modes`):
the screen's `Modes` turned into `flux-paneframe`'s, every field by
name, so one the screen gains stops the build there.
The lines kept. The terminal lifts the rows that have left its screen's
top and keeps them as lines (`Scrollback::keep`), so its screen holds
above it only the start of the line that goes on onto it. It lifts in
three places: at each `RowsWait`, inside the feed, as the screen asks;
at the end of every feed; and after every new size, when it first keeps
the rows the new size gave back and then lifts the whole lines it left
waiting. So no row goes past the screen's bound unlifted. One that does
is a should-not-happen: after each feed and each new size the screen's
count is read (`ScreenBuffer::lost`), and rows lost are an error in the
log with how many, once an episode and not once a feed (`lost.rs`,
`Lost`: said at the first loss, counted while each feed after loses
more, and the rest said when one comes that loses none).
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
so the erased screen is a scroll away. The column mode's clear (`CSI ? 3 h`, `l`)
blanked the rows where they were and moved none: there the
floor alone keeps the lines above from being drawn over a
screen their program has just cleared, which the frame's rule
would else do. One thing the
floor does not hide, and it is let stand: the rows that wait
above the screen are no line kept, so the start of a line that
went on onto the screen when the column mode cleared it is
still drawn above, where there is room (a test pins it). An
erase of the scrollback (`CSI 3 J`) wipes
the lines kept. A program that asks for its scrollback to go has
it gone, as in a plain terminal, and `clear`, which writes
`CSI 3 J`, `CSI H`, `CSI 2 J`, leaves nothing to scroll to but
the last screenful, under the floor. In a pane with marks the
lines the pane shows at rest stay: without marks they would be on
its screen, which this erase does not touch. A full reset (`ESC c`)
wipes too. No
clear told with the alternate screen in front changes anything
kept, as that screen
has nothing above it: it lifts nothing, and what was
kept is as it was once the main screen is back.
The frame (`frame.rs`; that kept lines are drawn above a screen with
room is the design's, `shell-design.md`, and the rule here, with what
follows from it and is let stand, is Claude's, not yet read by Matt). A
pane draws one column (`flux-blocks`' `Column`), at rest and scrolled:
every line kept, wrapped at the screen's width; then the rows that wait
above the screen (`ScreenBuffer::above`), the start of the line that
goes on onto it; then the screen, down to the lower of the cursor's row
and the last row with anything on it. The screen's empty rows under that
are no part of it. At rest the view's foot is the column's foot, but its
top is no further up than the floor: so where all that is over the floor
fits, it starts at the pane's top, or stands on the box (below). That is said
once, by `Column::rest`. The cursor goes with its row. A pane a part of a row
taller than its screen has a full screen at its foot, under that part of
the row before, with marks and without. Where no row is before it (after
a clear, or with no marks and no line kept) it is at the top, that part
blank under it. A screen made taller has empty rows at its foot, and the
frame shows that many more kept rows above: what was at the pane's foot
stays there. A frame with no blank in it holds no fewer rows than cover its
pane, the last empty where the column ends sooner. With the alternate screen in front
the frame is that screen and no more. A frame wraps the kept lines it
shows and no others, and at rest reads no more of the rows that wait
than cover it.
What follows from the rule, and is let stand: a program on the
main screen that moves its cursor to the top and erases
downward has room under its cursor, and for as long as it
leaves it so the pane shows kept lines above. And with a very
long line as the newest kept, a frame with room wraps all of
that one line to show its last rows.
The strips (all of it Claude's, not yet read by Matt). Above the first
row of each prompt a mark told of is a strip of Flux's own, as tall as
the last size told said, as a new cell is another number of rows for the
same points. It is room in the column, and every rule here counts it:
the rest, a scroll, a view's top, which may be part way down one. The
program is told nothing of it: its screen has the whole pane's rows
(Matt, 2026-12-22), so a command that fills the pane has all of it, and
its strip is a scroll away. A prompt left by Ctrl+C or an empty line has
one, and so has one whose start mark was missed and whose end was not. A
job's notice, what came before the first mark, a command with no prompt,
the alternate screen and a pane with no marks have none. One whose first
lines went past the budget stands above what is left of its command's,
but not over the floor. A screen cleared at a prompt (Ctrl+L) has the
prompt's strip on it again, and what was drawn before keeps its own
under the floor. One its shell draws again elsewhere with no mark, as
under a job's notice, has its strip there (`follow_the_prompt`), and
those of prompts it erased go.
The box a line is typed in (`input_box.rs`; the design's, with what follows
of it Claude's, not yet read by Matt). It has room at the pane's foot, as tall
as the last size told said, and `box_grows` more while open.
- All above ends over it and stands on it, the old Flux's rule: what is over
  the floor and does not reach the pane's top has a blank above it, which a
  scroll moves with the rest. With nothing under the floor nothing scrolls.
  With no box, so before the first prompt too, all starts at the top.
- It comes with a prompt's start, is open from that prompt's end until a line
  is taken there, and else dim. It heads the prompt it is open at, so that one has
  no strip, and its rows are in view only as far as something is on them.
- A line taken leaves it as tall, less a row for each the shell then draws the
  line on past the first: so what is above moves once, but where the box, two
  columns narrower, had two rows more. A command has one of one row, and has
  the pane once it has more live rows than fit above that.
- On the alternate screen there is none, nor in a pane with no whole row
  above it, nor while the prompt's block has gone past the budget. Then all
  is as with no box.
The view scrolled (`frame.rs`, and `Output`'s `scroll`, `rest` and
`hold_the_view`; each rule is Claude's, not yet read by Matt, where it is not
the design's). A view scrolled has its top (a `flux-blocks` `ViewTop`) at a
place above its rest, and is nothing else: one function says so
(`Under::scrolled_to`), so there is no view scrolled to its own rest.
`Terminal::scroll` moves the view by a `flux-math` `RowsUp`, a
part of a row and all: up as far as the column's top,
the oldest line kept, and no further, and down until
the rest is reached, where it is at rest again. The floor is
no bar: what a program erased is a scroll away (the design's).
`Terminal::rest` puts it back at rest. Each gives a frame only where the
view moved. Parts of a row that do not add up in an `f32` still
come to rest: a view within a thousandth of a row is at that
row (`flux-math`).
The cursor is in a scrolled view only where its row is, so one
scrolled out of view is drawn nowhere.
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
What is selected (`selected.rs`; Claude's, not yet read by Matt) is held by
place, so it stays on its text through output, scrolls and widths. It goes
with its first line, past the budget or wiped, and where the part of it that
is on the screen comes to be another text: looked at after each feed while any
of it is on the screen, and never after. One on the alternate screen goes with
that, and one on the main screen waits behind it.
Where the lines kept are not, row for row, what the library
would have kept had nobody lifted, each case with a test of
its own (`library.rs`). A spacer at the edge of a colored row
is in no color once lifted. A line written after a taller
size is not filled with its background, as no row comes in at the
screen's foot. A line that fills its row and ends on a blank is one row
where the screen had two. A cut wide
character that ends its line, brought up by a wider screen to
where one column is left, is its row's last here. And the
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
256 by its number (`OSC 4 ; n ; ?`). The form is xterm's: the
question's OSC with the color in
the place of its `?`, as `rgb:rrrr/gggg/bbbb`, each channel four
hex digits, a byte said twice, ended as the question was, by a
bell or by ST (`OscEnd`). Which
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
changes while Flux runs.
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
`feed` holds it. `osc`, the function in `feed.rs` that is handed a
program's bytes, and where a copy will be read, is not handed it, and
gives back `Answer`s alone. So what a later step reads of an OSC cannot
be put among the answers by a slip.
An OSC that names no color is read no
further than its first part: it is split into parts only where
that part names one, as a title or a copy may be megabytes. A
part that asks nothing is answered nothing and said at
debug, by its kind alone (`Unanswered`): no `?` in a color's
place, a color to set among them; no number from 0 to 255,
which is digits and nothing else, no sign and no space; numbers
and questions not in pairs; or a part past the cursor's color.
An OSC that names no color Flux has says nothing. Not answered,
and not read: `OSC 13` to `19`, the resets (`OSC 104`, `110`,
`111`, `112`), the light-or-dark report (`CSI ? 996 n`) and
XTGETTCAP. One thing is the parser's: a question cut short by a cancel, or by
the escape of another sequence, is told as one ended by ST, and
is answered so (Claude's, not yet read by Matt).
The marks (`marks.rs` reads them, `cuts.rs` cuts by them; all of it
is Claude's, not yet read by Matt, where it is not the design's). A
terminal made with a nonce acts on each mark at the mark's own byte;
one made with none reads no mark, and has all its lines in one block
of no command (`Terminal::blocks`; what the screen holds is in none
yet).
- A command's start takes the rows above the cursor's off the screen
  into the block before it, and begins its own. Its end takes every
  row down to the last written, and closes it with its code and time.
- A prompt's start takes nothing, as its shell may erase what is above
  it: its block begins at a line that is on the screen still.
- A folder is that of the prompts and commands started after it.
- A prompt's start ends a command that still runs, how not known, as
  its end was missed. So does the next start.
- A broken mark does what a whole one would, with nothing known: no
  code, no line, no folder.
- While a prompt is open (`Terminal::prompt`) the screen has it drawn
  again where it was (`flux-screenbuffer`, "A shell's prompt"). The
  generated comparison leaves that out; `marks_view.rs` pins it.
- On the alternate screen nothing can be taken: a start or an end told
  there waits, in order, and is done as the main screen comes back
  (`owed`). Until then the command that opened it is said to run.
- A prompt told of there puts the main screen back first: its program
  died, as only the pane's own shell signs. The modes it set stay, a
  hidden cursor too. (Claude's, not yet read by Matt.)
- A budget of lines holds as many more as the pane has rows, as
  those are lines its screen would else have: so a pane asked to keep
  none still shows what a command printed.
What a pane shows is what one without marks shows, but for this,
each pinned in `marks_view.rs`:
- A program that goes up past its own first row, or to a row by its
  number, stops at or counts from its own output's top: it cannot
  write over what was there before it.
- A command that ends with the cursor part way along a row, or over
  rows it wrote, has the next prompt on a row of its own under all of
  them.
- After `clear` has run, a scroll up finds one blank row more.
- A pane made shorter keeps rows under the cursor that
  would else be cut; one with a budget smaller than its rows, made
  taller, shows some lines more; and an erase of the scrollback in a
  pane made taller leaves the lines drawn above its screen.
The facts (`Latest`'s `facts`; all of it is Claude's, not yet read by
Matt): the folder said last, the newest prompt (its block, folder and
branch, which `branch_is` is told), the command that runs, its block,
line and title, the last that ended, its block and how, and the last
that failed, its block. How many prompts have opened, as two may be one block.
Whether the box is open, so who has the keys: the frame's is the same (`Laid`).
- Only signed marks tell them: a pane with no marks has none.
- A folder is not known after a broken mark of one, nor how a command
  ended whose end was missed. A Ctrl+C or an empty line ends nothing.
- Those two outlive their blocks. The newest prompt goes with its own,
  as where a job floods between a command's end and the next prompt.
- A title is the command's that runs as it is set (`titles.rs`), and
  goes with it. One set before is not, nor the same put back, as an
  editor does on leaving. A theme's hooks run before the start's mark
  and after the end's, so theirs never is.
- A reply is no fact, nor is a command's start: `Latest` gives each once, in
  order (`replies`, `started`), and either wakes a pane nobody sees. A broken
  reply is none, nor is a start whose line was not said.
The reader says in the log what it could not read: a forged mark at
debug, once a pane, and a broken one of the shell's own as a warning,
once a pane for each kind and fault, as a fault of the script comes back
at every prompt. At a shell's end (`end`) it says at debug that a shell
given a nonce never sent a mark, as where an `/etc/zshenv` sets
`ZDOTDIR`; a pane closed by hand is dropped before that, unsaid. A batch
(mode 2026) is not held back yet.
Of Flux's crates it names `flux-screenbuffer`, `flux-blocks`,
`flux-cells`, `flux-marks`, `flux-paneframe`, `flux-palette`,
`flux-color` and `flux-math` (and `flux-testlog` for its tests), and a
test keeps it from naming the window, the GPU, the views, the engine, a
theme or the library. Its public tests are `tests/flux_terminal_tests/`.
Two are proofs, with dice of 300 fixed seeds. `generated.rs` holds the
frame, at rest and scrolled, to the rows of a second screen never lifted
from, but for the five things pinned in `library.rs` (above). `generated_marks.rs`
holds each take of a pane with marks to that of one fed the same bytes
with no nonce, and its facts to the marks sent.
