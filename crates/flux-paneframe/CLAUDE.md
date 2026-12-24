# flux-paneframe

What one pane's shell shows at a moment, as a
value. A `PaneFrame` is the screen's size in cells (`flux-math`'s
`GridSize`) and its rows in view, top first (`flux-cells`' `Row`):
whoever draws one needs nothing else of the shell, and a test
makes one by hand. The rows in view are not all the screen's
own (`flux-terminal`, "The frame"), and the cursor's row is counted
from the frame's top. A frame says nothing of which rows are which. A
view between two rows says how much of its first is off its top
(`scrolled_off`, a `flux-math` `RowPart`), and one laid out in a part of
a row more than its screen has says that (`with_over`): no alternate
screen is, nor what stands where there is no shell. Its `strips` are the
rooms above prompts that are in view (`flux-blocks`' `Strip`): each says
how far down the pane it is, which row it is above, and what it heads
(the prompt's block, folder and branch, and the command with its line and
how it runs or ended), as owned values. Where rows lie is said once, by
`runs`: rows with no strip between them and where the first has its top,
for those with their tops in the pane. With no strip that is one run.
(That a frame gives strips with their places and not one for each row,
and names `flux-blocks` for what they head, is Claude's, not yet read by
Matt.) It also holds the program's cursor (`cursor`, a `flux-cells`
`Cursor`, or none): `PaneFrame::new` makes one with none, and
`with_cursor` gives it back with one. A `Latest` is what a shell gives
each time it is asked, one value: the frame, and whether the shell has
ended (`ended`, true at every take after its end), so that what happened
since the last asking comes with
the frame it belongs to. Its frame is an `Option`: none says the
screen shows what the last frame given did, so a shell with nothing
new copies no rows. At every take it also says what the shell's marks
tell of it (`facts`, a `Facts`; `flux-terminal`, "The facts"), as that
may never be in a frame, and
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
a turn of the wheel goes, with nothing asked of the shell.
`Modes::default()` is what a new screen has, the wheel as arrows on.
`Modes` is this crate's own type and not the encoder's `Asked`, so this
crate names no `flux-keys`, and not the screen's, so the views name
no screen. Of Flux's crates
it names only `flux-blocks`, `flux-cells` and `flux-math`, and a test keeps it
from naming the window, the GPU, the views or the engine
(`tests/flux_paneframe_tests.rs`, with its other public tests).
