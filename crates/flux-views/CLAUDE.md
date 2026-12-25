# flux-views

What Flux shows, built SwiftUI's way. A `View` lays
itself out in the bounds it is given, adds itself to a `DrawList`
(`draw`), and says what of it is under a point (`hit`), both from
the same layout. A `Hit` is a place and never a deed: a `Button`
with its `Action`, a part of one surface (`SidebarHit::Row`), or a
pane of the tab in front (`Hit::Pane`, by its id). The
same hit means one thing to a left press, another to a right one
and another to a resting pointer, and the engine decides which; a
new thing to press is a new variant, and the compiler asks the
engine for its arm. A hit also says whether a pointer resting
there changes what is drawn (`shows_the_pointer`: a button and a
row do, the search field and the edge do not). What is on screen is one of three kinds
(Matt, 2026-12-20). What Flux is about (the `Mux`, the settings, the
theme, the keymap) is a crate of its own that draws nothing. A
thing on screen with state of its own is one object that holds its
state, takes its input and draws itself (`Sidebar`, `TextField`): no second
type holds its state for it, and `draw(&self)` cannot change it. A
thing on screen with none is a plain value built for one draw and
dropped (`IconButton`, `Tooltip`, `NoticePill`, `TitleBar`,
`PaneView`, `Root`). Nothing that
can be worked out is stored: the mark under the pointer is worked
out at each draw. `Root` is the whole window, built for one draw
or hit from what the engine's state holds
(`Root { sidebar: &Sidebar, .. }`). It lays a
`TitleBar` across the top, Flux's own strip where the system's title
bar was, with the sidebar button right of the window's own buttons;
the sidebar and the main area start below it. The `MainArea`
(`main_area.rs`) holds two things. One is its padding, which it
is made with: the settings' `[window] padding_horizontal` and
`padding_vertical`, applied as the old Flux applied them, to the
room all the panes share and never inside a pane, so two panes
are a gap apart and no more. `MainArea::panes_room` is the one
function that works that room out, the main area less the
padding at each of its sides (`Rect::inset`): what is drawn,
what a press lands on and `Root::panes_room`, which the engine
sizes the shells by, all come from it, so they cannot disagree.
The other is the gap a press took hold of,
as the sidebar holds its edge: `take_hold`, then `drag` hands the
mux each move, with the least a pane may be, until `let_go`, or
until the mux says the gap is gone. `MainArea::split` splits the
pane in focus with that same floor. The floor is the old Flux's
rule (`pane.rs`, `floor`): 20 columns and 2 rows of the terminal's
cell (`LEAST_PANE_COLUMNS`, `LEAST_PANE_ROWS`) and half a cell
more each way, so a pane at its floor still holds them once its
room is cut to whole cells. Both are handed the cell, so the floor
grows with the font. The padding adds nothing to it: it lies
outside every pane, so a pane at its floor still holds its 20
columns and 2 rows. As the old Flux's was, it is that over the box. It reads the tab in front
from the `Context` and draws its panes as the old Flux did, a
line down the middle of each gap (`divider`) and, while the tab
has more than one pane, a line round the pane in focus
(`pane_accent`) that runs over a gap's line where the pane meets
another and along the main area's edge where it does not. A
gap's line and the outline go on through the padding to the main
area's own edge (`reach`, the old Flux's `room` and `outer`): the
padding is inside the outline. Under
those lines each pane draws what its shell shows: a `PaneView`
(`pane.rs`), built for one draw from the pane's `PaneFrame`,
adds one `CellGrid` from the pane's top left, clipped to the
pane, at the size of the terminal's font; a blank cell adds
nothing, and no cell past the columns and rows the frame says
are drawn (`PaneFrame::runs`). Strips of Flux's own among the rows
take room that is no whole number of rows, so each run of rows
between two is a grid of its own, as far down as the frame says. In
each strip is a `BlockHeader` (`block_header.rs`; its look is the old
Flux's where the plan's defaults say nothing, and what follows is
Claude's, not yet read by Matt): a line across the pane at its top; at its
left the folder, from `~`, in the terminal's blue, and the branch in the
text's color, as `git:(main)`; at its right the time, in cyan, before it
the code in `sidebar_failed`, or while it runs a dot in `sidebar_running`;
and past those 22 points kept for a menu button. The line is bright blue
at half, and `sidebar_failed` where the command failed. With no command
there is no right end. The command is not said, as it stands right under.
Room goes to the right end, then the folder's last name, then the branch,
cut at its end, then the rest of the folder. A time is said in its two
largest units, cut and not rounded (`took.rs`): `7ms`, `0.4s`, `3s`, `1m
12s`, `2h 5m`; one that runs from its first whole second. A header is 22
points at any font. A line typed at a prompt is bold, as in the old Flux.
Where the frame has room for the box a line is typed in, a `BoxView`
(`input_box/draw.rs`) is at the pane's foot and the rows are cut above it. It
is the old Flux's: a line over it and one under, 8 points inside each, `❯`
before the text's first row and two blanks before the others, and dim with no
caret in a pane without the keyboard. The folder and branch are in it. What is
typed is an `InputBox`, whose owner gives it its keys and its pane's columns and
hands it on by `Frames`, with who has the keys (`BoxShown`). In the columns the
mark leaves it wraps as zsh does (`wrapped.rs`; a tab is blanks to the next
eighth, and a tab in what is run). `fit`, asked after each change, keeps
the wrap, moves the rows in view no more than the caret needs, and says how
much taller than one row it is to be: ten rows, or half the pane with its
header, at most (Matt, 2026-12-22). A caret past a full row has a row. Up and
Down keep a column, and from the first and the last row walk the `History` lent
(`walk.rs`); Escape, an edit, Enter or Ctrl+C ends that. Whoever shows the
history as a list moves the walk too (`stand_on`), and ends it with the command
in the draft's place as one edit, so that an undo has the draft again. Tab is its owner's to
answer (`BoxKey::Completes`), by `replace`: other text for a part of its own,
as one edit. What is drawn beside its text is handed on with it (`BoxShown`):
what its parts are (`Painted`, whose `Ink` has the old Flux's colors, a line
under what is on the disk), and in gray what is offered after it, a line cut
with a mark (`beside.rs`). It is typed and pasted
to 64 KiB at most; what is handed back may be over. Control characters are not
pasted, and a command with one is passed over. (Claude's, not yet read by
Matt, where no name is.) A frame
between two rows has its first grid start above the pane's top, and the clip
cuts it. The view holds no rule
of its own for where a row lies, and the cursor goes with its row. Each
cell is drawn as its program asked. How is worked out in one
place, `look.rs`, with no draw: `Looks` is the theme and the
terminal's style (`TerminalStyle`, below), and its `of`
turns a `flux-cells` `Cell` into a `Look`: the color of its
text, or none where no character is drawn; the color behind it,
or none where it stands on the pane's own; its weight and its
slant. Every rule there is the old Flux's. The default
foreground is the theme's `foreground`. What each of the 256
is, is the theme's to say (`Theme::indexed`): the views hold no
number of it. Bold text in one of the
first eight colors takes its bright one where `bold_is_bright`
is on, and not while it is dim too. Swapped colors put the
text's color behind the cell, the theme's `foreground` where it
is the default, and the background's in the text. Dim text
keeps 0.66 of its color and takes the rest from what it stands
on (`DIM_STRENGTH`), after the swap. Whether a cell's character
is drawn is the cell's to say (`shows_its_character`): hidden
text and a space show what is behind them and no character. A
cell that is bold or italic is
drawn as it says, bold upright or regular italic, and only a
cell that is neither takes the weight and the slant of the
settings' font. What is behind the cells goes in the grid as
`Fill`s, and a row's fills are a function of that row's looks
and of nothing else (`fills` in `pane.rs`): one for each run of
cells side by side with
the same color behind them, text in them or none, and none for
a cell on the default background, so a status line is one fill
and an empty screen none. A run ends where the color changes,
at a cell on the default background and with its row. Where two
types named `Cell` meet, `flux-cells`' is `Written` and the draw list's
is `Drawn`. The pane draws its
program's cursor too, as one more fill of the same grid, in the
theme's `cursor`, on the cursor's one cell and added after every
row's own, so it is on its cell's pixels, over what is behind
that cell and cut by the pane's clip with the rest. On either
cell of a wide character it is on both, in every shape, and a bar
at the first one's left edge: the old Flux's rule. The frame's
row says which cells those are (`flux-cells`' `columns_of`), and the
frame's cursor stays a place. A wide character whose second cell
was erased, or is past the last column drawn, has one: the cursor
on it is one cell, and so is its ink (`wide.rs`, `shows_within`). It is a
place and no cell of a row's: past a line's last character, on
a row nothing is written on and on a screen with no row at all
it is drawn all the same. `cursor.rs` says what is drawn, with
no draw (`DrawnCursor::of`): nothing where the frame has no
cursor, where its program hid it, or where it is on no cell of
the frame's own size; else, in the pane a key typed now would
go to, the shape the program asked for, and the settings' where
it asked for none (a block is a `Whole` fill, an underline a
`Foot`, a bar a `LeftEdge`); and in any other pane, and in every
pane while the window has not the keyboard, a `Border`, whatever
shape was asked for: where a cursor is, and that typing does not
go there. That a program's shape wins over the settings', and
that a cursor not typed at is a border and not nothing, are
both Claude's, not yet read by Matt. How thick each line is,
is said there too, in points: an underline is 0.12 of the cell's
height, the old Flux's, and 2 points at least; a bar is as thick, and a
border's side is one point. (Points for the
least, the bar's thickness and the border's are Claude's, not
yet read by Matt.) The character under a block is drawn in the theme's
`cursor_text`, the old Flux's rule, which is the theme's
background unless a theme says otherwise: that is a `Look`
changed after it is worked out (`Looks::under_a_block`), and
`Looks::of` takes nothing more. What is behind that cell is left
as it is, and the block is drawn over it. An underline, a bar and
a border are drawn over the character (`DrawnCursor::fill` asks
for it), which keeps its own color: under a full block, which
leaves none of its cell clear, they would not be seen (Claude's,
not yet read by Matt). The view is
handed who has the keyboard and works nothing out: `Context`
says which pane has it (`has_keyboard`: the pane a key typed
now would go to, while the window has the keyboard, and none
while the sidebar's search has the keys or the window has not
the keyboard), one fact, as no view needs the two apart, and
`MainArea` hands each `PaneView` whether it is that pane
(`typed_at`: the sidebar's `has_keys` is another thing, and
does not count the window). No cursor blinks: a
shape that was asked for as blinking is drawn steady. Not drawn
yet: text an input method is putting together, at a program's cursor. In a view
scrolled the cursor is the frame's to say: it is drawn where
the frame has one, on the row the frame says, and a frame of
rows above the cursor's has none. `Root::caret_area` says nothing for a program's cursor. A pane
has no inset of its own: its place is already
inside the padding, so its clip is its whole place, and its last
column and row are whole, but for a view scrolled to between
two rows. The views are
handed frames as values and know no shell. They ask for one
through a trait, `Frames` (`frames.rs`): `frame` gives a pane's
`PaneFrame` by its id, or none, `running_since` when its command
was first seen to run, and `row` what a tab's row says (`RowSays`,
below), as `Measure` is all they ask of the renderer. Whoever keeps the
shells implements it, and so does a plain `HashMap` of frames, which is
what a test hands, and has nothing to say in a row. A pane
there is no frame for is drawn empty, and the view says nothing:
whether that should ever be is its keeper's to know and to say,
as a view built for one draw could only say it at every draw.
`MainArea::pane_sizes` says the heights of each pane of a tab in a room
(`PaneHeights`) and how many whole cells it holds, `CellSize::fit` of
the pane's whole place and never less than one column and one row
(`LEAST_GRID_COLUMNS`, `LEAST_GRID_ROWS`), in a place smaller than a
cell too: a PTY of no rows or no columns is one no program can draw on.
It is the one rule for a pane's size, which the engine sizes the shells
by.
A point in a gap hits the gap (`Hit::Gap`, with the mux's
`Divider` for it), one inside a pane hits that pane, and one in
the padding hits nothing, as in the old Flux.
`Root::panes_room` says where the panes lie, inside the padding,
for whoever moves the focus by an arrow or sizes a shell. `Root`
draws the title bar, the main area, the sidebar over it, as a rail
that is open lies over the panes, and over both the
menu that is open (below), and over that the
`NoticePill` (`notice_pill.rs`) while the `Context` has a notice:
the old Flux's pill, one line in the middle near the main area's
top, in the theme's `notice_bg` for a warning, its words cut with
a mark where the main area is too narrow for them. A press on it
goes to what is under it, but for a menu. Whatever cuts a line of text to the room it has
(the pill, the text field) asks `fit.rs`: the longest start or
end that fits, or the start with a mark after it. No view
searches for the cut itself. The `Sidebar` (`sidebar.rs`; it is drawn
by `sidebar/draw.rs`, its head, and `sidebar/rows.rs`) holds which form it is in, how
wide it is in full and its search `TextField`, with private fields,
and says what a press on one of its places does (`press`), what a
key does (`key`) and whether typing is its own (`has_keys`,
which whoever sends keys their way asks, and no field of the
sidebar's). The tabs are the mux's: it reads them from the
`Context` at each draw and keeps none, and a press on a row is
handed the `Mux` to change. It is made in a `SidebarForm`: `Full`,
`Rail`, or `Hidden`, which knows whether it comes back as a rail.
Inside, a private `Form` is the same three, and its rail carries how
far it is open (`Reveal`, `sidebar/reveal.rs`), so a hidden sidebar
can never be said to be open (the shape is Claude's, not yet read by
Matt). Its widths and what the clock does to it are the form's to
say (`sidebar/form.rs`), and the `Sidebar` hands them on. `toggle` hides it and shows it as it was;
`toggle_rail` makes it a rail or full, and from hidden shows a rail,
as the old Flux did; a rail always comes back closed.
A rail is the old Flux's: 48 points (`RAIL_WIDTH`), an icon with a
row's inset and padding on each side, which opens to the full width
over the panes while it is pointed at. It takes 170 ms
(`RAIL_TRAVEL`), eased (`1 - (1 - t)^3`), and turned round it sets
off from where it is. A `Reveal` at rest holds no moment, and one
that moves is asked how far it is at a moment it is handed: a view
reads no clock, and a test that reads the source keeps it so.
Three widths, each said once. `room` is what the sidebar takes from
the panes, the rail's own however far it is open, and `Root`'s main
area goes by it alone, so no pane moves and no shell is told a size
as a rail opens. `drawn_width` is how wide it is drawn at a moment.
`reach` is how far across the pointer is its own, for what opens it
(`Root::sidebar_reaches`), a press, the wheel and the pointer's
shape, as in the old Flux: on its way open a rail has its full width
at once, as its edge goes far between two frames, and on its way
closed what is drawn. `aim` opens a rail that is pointed at, or
whose search field has the keys, and closes any other. A rail that
moves keeps its own pace: `next_frame` is when its next frame is due,
16 ms after the last (`RAIL_FRAME`) or when it arrives, and `tick` is
true once that has come, once for each however often it is asked; at
rest there is none. `width` is its width in
full, which is the one saved: a rail's never is. Hiding it or making
it a rail takes the keys from the field and lets go of the edge.
In full its right edge can be dragged, as in the old Flux: a press
within 3 points of it takes hold (`SidebarHit::Edge`), and until it
is let go (`let_go`) the sidebar is as wide as where the pointer is
(`drag`), in whole points, between the old Flux's narrowest and
widest for a drag (120 and 480; the settings file may say from 60 to
2000). While it `holds_pointer`, no move is anything else's. A rail
has no edge to drag, open or not.
All of it is laid out in the width drawn at that moment and clipped
to it; a title is clipped to its row's room, short of the edge. It
draws a head, then a row for each tab. The head is a band of the
theme's `background` (the rows lie on `tab_bg`) with a line under it:
the plus that opens a tab at its left, over the rows' icons, and after
it the search field. The plus is there in a rail too, closed or open,
so it never moves (Matt, 2026-12-23: "I want it on the left all the
time"; it takes the place of his picture of 2026-12-20, which had it
at the right). The field is laid out as the open sidebar has it, and
a rail uncovers it as it opens. (The band in a rail is Claude's,
not yet read by Matt.) The rows are in the mux's order, the
old Flux's 46 points apart in both forms, so each icon is at the same
place in both, with the one in front marked and the row under the
pointer marked fainter, down to the last row that fits whole. A row is
an icon for a shell (`SquareTerminal`) with a dot on its corner, and
after it the tab's folder over a dim line, as in the old Flux; the words
fade in as a rail opens, and the dot is there in a closed one. What it
says is a `RowSays` (`row_says.rs`), values asked for once a row at each
draw: the sidebar knows no pane and no fact of a shell.
`sidebar/words.rs` alone chooses the words: the dim line is the command
that runs, as typed, and the branch, `cargo build · main`; either alone;
or none, with the folder in the middle of the row. A program's title
takes the first line, and the folder the command's place,
`orbit · main`: the old Flux's rule. The `Dot` is `Running`, `Finished` or
`Failed`, and the order of that enum alone says which of a tab's is
shown: the bell, a program waiting for keys and one that asks for you go
in there. No row has a time in it. (Claude's, not yet read by Matt: what
is before the branch is cut first, down to a third of the line; a
command is its first line with anything on it; a rail's words are cut
for the open panel.) All of these words, and a header's, are made a line
in one place (`one_line.rs`): 500 characters at most, before anything is
measured, and with a mark for what would not show as itself. Any other
point on the panel is `SidebarHit::Ground`: it takes the keys from
the field and does nothing else, and no press, wheel or pointer's
shape there is the pane's beneath an open rail.
A `Menu` (`menu.rs`) is a list to pick one row of: it
holds the row chosen and which are in view, and its owner has the rows
(`MenuRows`, by number, asked for only those in view) and says what its keys'
`MenuAnswer` does. The row chosen is always in view, for which `fit` is asked
after each change. It is drawn by `MenuView` (`menu/draw.rs`), by one layout for
a draw, a hit and how many rows are in view (`Root::menu_rows_in_view`): clear
of what it is for (`anchor`), inside its pane from side to side, and above or
below it in the pane, or over the panes beside where the pane has no room for
two rows. The old Flux's look and rules, less its shadow and the card beside it
that said more of a file. Nothing under it is marked or pressed, and a press on
a notice over it is on no row (`Root::on_the_menu`). `Frames::menu` has the one
there is. It has two kinds (`MenuKind`): `Names`, at a word in a box and as wide
as they are, and `Titled`, the commands run before, over the whole box
(`MenuStands`) and as wide as its pane, with a title, the keys, and when each
ran at the right; that one is there with no row too. What stands out of a name
is only ever its beginning (`typed`).
(Claude's, not yet read by Matt.)
A `TextField` is one
line to type in (`text_field.rs`, and `text_field/draw.rs` for its
drawing): it holds what was typed, where the caret is and whether
the keys go to it (`focus`, `blur`). The editing is a `LineEdit`'s
(`line_edit.rs`), the box's too, made to hold one line or several (`Holds`):
the old Flux's, with Ctrl+A, E, K, U and W. All but W go by the line, and K
at its end joins the next. Its text, caret, selection and undo are a `Typed`
(`line_edit/typed.rs`): Shift with a move selects, Alt goes by a word and Cmd
to the line's end, and an edit takes the place of what is selected.
`Root::spot` says which part of a pane a point is in, for the pointer. `Debug` prints none of it.
`key` takes a key and says what it did (`Answer`); without the keys a field
takes none. It holds one line: control
characters and line breaks are left out. `paste` puts pasted
text in at the caret as text an input method made goes in: the
lines of a paste are joined, what was being composed is ended,
and a field without the keys takes none (`Sidebar::paste` hands
it to the search field). What an input method is
putting together (`compose`) is the field's to show and no part
of its text: it is kept split where the method marks it
(`line_edit/composing.rs`, a `Composition`), and drawn at the
caret with a thin line under it and a thicker one under the
marked part, each a rect, as the draw list has no underline.
`composed` puts what the method made in at the caret, as typed
text goes in. Composing with no text ends it; `blur` drops it;
Escape drops it and the field keeps the keys, so a second Escape
is the owner's. While text is composed no other key is the
field's. The caret is drawn where the method's own is, and not at all while
the method marks a part or says it shows none. A marked part
that is no run of whole characters is an error in the log, and
none is marked. `caret_area` says what the system is to keep its
list of candidates clear of: the text being composed, else the
caret, and nothing without the keys. It draws an icon, then
the words, or its placeholder while there are none, and a caret
only while it has the keys. While typing, the words before the
caret keep their end in view and those after it are cut where the
field ends, as in the old Flux.
Every button that is
an icon is an `IconButton`: an icon, the `Action` a click runs, and
whether it is `on`. It draws the old Flux's wash behind the icon
while the pointer is on it or it is on, as the sidebar's button is
while the sidebar shows; a new icon button is one more of these,
never a view of its own. Under the pointer it also has a `Tooltip`,
made from its action alone: the action's label and the keys the
keymap gives it, so a rebound key is the one shown. `Root` draws the
tooltip last, over whatever is under the button. A `Context`
carries what all of them read: the moment of the draw or the hit
(`now`), as whoever reads the clock hands it; the `flux-theme`
`Theme`, its colors
read under the theme file's names; where the pointer is; the
`Keymap`; `text`, which measures a line of text (`flux-font`'s
`Measure`; the renderer implements it, and tests use a made-up one);
and what Flux is about, for whatever shows it: the `flux-mux` `Mux`
(`tabs`), the home folder that cuts its titles short, each
pane's `flux-paneframe` `PaneFrame` by its `PaneId` (`frames`, a
`&dyn Frames`),
how the settings say the terminal's text is drawn (`terminal`,
a `TerminalStyle`), which pane has the keyboard
(`has_keyboard`, for a pane's cursor), and the
`flux-notices` `Notice` showing at the moment of the draw, if
any. A `TerminalStyle` (`terminal_style.rs`) is one value, with
private fields: the `Font` of the terminal's text (`font`),
whether bold text takes the bright one of its color
(`bold_is_bright`), and the cursor's shape where a program asks
for none (`cursor`, a `flux-cells` `CursorShape`). It is made
by `TerminalStyle::new`, which takes the font and has the rest
as the settings have it where their file says nothing (bold as
bright, a block), and changed by a method for each thing set
(`with_bold_is_bright`, `with_cursor`), as a `Cell` is. So one
thing more the settings come to say of
that text (a cursor's blink) is a field and a method there, and
touches only who sets it. It is the views' own type, as `Context`
is: the views read it, the engine makes it, and nobody else names it.
Everything is in points, so no view knows the scale. The views name
neither winit nor wgpu, nor the renderer, but for a pixel test.
Its public tests are `tests/flux_views_tests/`; one reads the source
(`seam.rs`): no view names a pixel type or `CellPixels`. The pixel
tests are `tests/capture.rs`. The public tests and the private each make
a `Context` of a `Given` by a trait of their own (`AsContext`), as
`flux-testscene` cannot name `Context`.
