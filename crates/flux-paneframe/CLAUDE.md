# flux-paneframe

What one pane's shell shows at a moment, as a
value. A `PaneFrame` is the screen's size in cells (`flux-math`'s
`GridSize`) and its rows in view, top first (`flux-cells`' `Row`):
whoever draws one needs nothing else of the shell, and a test
makes one by hand. The rows in view are not all the screen's
own: where the screen has room, the first of them are lines
kept from above it, and the cursor's row is counted from the
frame's top (`flux-terminal`, "The frame"). A frame says
nothing of which rows are which. A frame of a view scrolled to
between two rows says how much of its first row is off the
view's top (`scrolled_off`, a `flux-math` `RowPart`, none
unless `with_scrolled_off` says), and holds one row more than
its screen has, as that much of the row after the last is in
view. That rule is said once, by the frame: `rows_drawn` gives
how many rows are drawn of a screen of so many with a part off
its top, for whoever makes a frame, and `drawn` gives a
frame's own columns and rows drawn, for whoever draws one. It
also holds the program's cursor
(`cursor`, a `flux-cells` `Cursor`, or none): `PaneFrame::new`
makes a frame with none, as what stands where a shell could not
be started has no program, and `with_cursor` gives the frame
back with one. A `Latest` is what a shell gives each time it
is asked, one value: the frame, and whether the shell has ended
(`ended`, true at the take after its end and at every take
after), so that what happened since the last asking comes with
the frame it belongs to. A title and a bell are fields added
later. Its frame is an
`Option`: none says the screen shows what the last frame given
did, so a shell with nothing new copies no rows. It also says
what the shell's program has asked for (`modes`, a `Modes`:
`app_cursor`, the arrows in their application form; `in_front`,
which `Screen` is in front, the crate's own enum; `mouse_reports`,
whether it asked to be told of the mouse; `alternate_scroll`,
whether the wheel is arrows on the alternate screen;
`bracketed_paste`, whether it asked for marks round a paste; and
`focus_reports`, whether it asked to be told of the keyboard
gained and lost), at
every take, with a frame or with none: whoever holds the pane
keeps the last and turns a key into bytes by it, and says where
a turn of the wheel goes, on the thread
that draws, with nothing asked of the shell. `Modes::default()`
is what a new screen has, the wheel as arrows on. `Modes` is this
crate's own type and not the encoder's `Asked`, so this crate
names no `flux-keys`, and not the screen's, so the views name
no screen. Of Flux's crates
it names only `flux-cells` and `flux-math`, and a test keeps it
from naming the window, the GPU, the views or the engine
(`tests/flux_paneframe_tests.rs`, with its other public tests).
