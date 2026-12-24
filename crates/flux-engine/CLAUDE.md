# flux-engine

The app: a library, and the `flux` binary, whose
`main` only calls the library's `run` (`run.rs`): what this file
says `main` does, `run` does. It asks
`flux-paths` for the state and settings folders, starts the log,
and reads the
settings (`settings.rs`) before the window opens, as its title and
size are settings (at the first start there is no file, and the
default one is made there). It says once which shell every pane
starts (`shell_choice.rs`): `SHELL` and the search path are read
there and nowhere else, `flux-shell`'s `choose` picks, and a
shell that stands in for the one named is a warning. Whether it
is a login shell is the old Flux's rule where its settings say
nothing: one on a Mac, as a Mac's terminals start one, and not
on Linux (`LOGIN_SHELL` in `constants.rs`; the settings'
`[shell] login` is not read yet). The home folder and the
person's `ZDOTDIR` are read
there too: `run` and what it calls are all that read the
environment. It writes the shells' script files, before the
window opens (`MarkedShells`, below). `[terminal] option_as_alt`
goes two ways at start
(`keyboard.rs`, as `terminal_font.rs` is for `[font]`): the
window's config is told which Option keys are Alt
(`window_config` in `run.rs`), and the keyboard a key typed to a
shell is read by is made once, a `flux-keys` `Keyboard`, from
the platform (`ON_A_MAC` in `constants.rs`, the one place the
engine names the platform for it) and the setting; the log names
it. Then it gives
`flux_window::run` a window config
and `Engine::start`, which is handed the window, its `Waker` and
what `run` read (`Settled`: the settings, the keymap, the
keyboard, the settings folder, the home folder, the shell to
start and what its marks need); the
engine
owns the window and the renderer from then on, implements `App`, and
asks for its own redraws. It meets both through traits
(`parts.rs`: `EngineWindow`, `EngineRenderer`, what it asks of
each and no more), which `Window` and `Renderer` implement, and
is built on the three of `Parts` (a window, a renderer, a
clock), so its
own rules are tested with stand-ins
(`tests/flux_engine_tests/fakes.rs`)
that note what they were asked: a frame is asked for only when
an input changed what is drawn, a resize draws at once, every
input ends a resize first, the window is told the pointer's shape
only on a change and the caret's area only on a change, and
`Saved` is handed the width at rest. A new
thing the engine asks of the window or the renderer is a new
method on the trait, and the stand-in notes it. Of the renderer
it asks `flux-font`'s two traits besides: `Measure`, and
`CellPixels`, the terminal's cell in pixels. A third trait
there is the `Clock`: the engine is the one thing in Flux that
reads the time, and it hands the router (below) the moment
with each input, each draw and each `before_sleep`, so no model
or view asks the time and each is tested with made-up moments
(the engine's own rules with a clock the test sets). At
`before_sleep` it asks the router what the clock alone
changed (`Router::tick`: a notice whose time is up, a rail that has
moved on), asks for a frame if anything did, tells the window where
the caret is, as a rail may have slid to it,
and tells the window the next moment
something will (`Router::next_wake`). A thread other than the
one that
draws never touches the state. It tells the engine: it puts a
`News` (`news.rs`, an enum of what can be told) in the engine's
`Inbox` through a `Messenger` (`inbox.rs`), which puts it in and
then calls a `Wake` (`wake.rs`): the engine's own wake, a plain
function that can be cloned, made at start from the window's
`Waker` and in a test from a counter, so the thread names no
window. The engine keeps none: whatever starts a thread later is
handed a clone where `Engine::start` makes it. A `News` is never
printed whole, as news will come to hold what the person typed:
the log gets its kind (`News::kind`).
The engine owns the inbox. At `App::woken`, and before every
sleep, so that it never sleeps on news it has not looked at, it
takes all that was told, hands each to `Router::hear` with the
clock's moment, and asks for one frame if what is drawn changed.
A wake does not end a resize, as an input does: it is not the
person's doing. Two things are told today: a write to the
settings file that was not made (`NotSaved`: the changes, and
the `WriteError` as its cause), and a pane's shell with
something new (`News::Shell`: the pane's id, and nothing of what
is new, which is taken from the shell on the thread that draws).
It decides nothing. What does is split in two, the app's data and
what routes each input to it, so that the compiler and not a test
keeps what fills the panes in step (Matt, 2026-12-23). How that is
done, a door between the two, and the name `Door`, a stand-in
until Matt chooses, are a Claude's, not yet read by Matt. The
name `Router` is Matt's choice (2026-12-23).
`State` (`router/state.rs`) holds all of the app's state
with no window or GPU, the `flux-mux` `Mux` and the `Theme` among
it and what the views need of the window (`WindowShape`: its size
and its buttons' width). It is its fields and how it is made, and
no more: it takes no input, routes nothing, and is not public.
`Router` (`router.rs`) is what the engine and the tests
drive, with no window or GPU either: it takes the `Input`s,
builds the views, and gives back the `DrawList`. It routes and
holds no rules, and no state: the door is its one field, and
stays so, as a field with state of its own beside the door would
change with no keep after it, and the compiler would say nothing
(a test holds it, below). An area with state of its own is a type
of its own, with private fields, that `State` owns, as a field,
and the router hands its hits and keys to (the `flux-views`
`Sidebar`).
The old Flux's app was one type across a hundred files,
each free to reach every field; here the compiler keeps the parts
apart. A rule lives in the part or the model crate, never in an
arm of the router.
The door (`router/door.rs`, `Door`) holds the `State` in a
field private to its file, and gives four things and no more. Its
making, from a `StateStart` and a `Handed`: the panes are kept
once before anyone sees the state. A read: `state`, a `&State`. A
change: `change` is handed the `Handed` and a closure, hands the
closure the `&mut State`, and when the closure is done makes what
must hold after any change hold (`make_it_hold`), both always: the
rail is aimed (`rail::aim`), then the panes are kept (`panes::keep`).
The rail is aimed there as any of many changes may open or close it,
and none has to say so (Claude's, not yet read by Matt). The closure
says whether what is drawn changed, and `change` gives back one
`bool`: that, or that the rail set off, or that the keep changed
what a pane shows. And the clock's way in, `tick`: it is handed a
moment and no `Handed`, so it could keep no panes, and it hands the
state to `router/clock.rs` alone. That file is what the clock
changes and when to wake for it, a line a thing in each of two
functions side by side (`tick`, `next_wake`): a notice whose time is
up, and a rail that moves on. Neither changes a tab or the panes'
room.
Nothing else gives a `&mut State`, and the closure
cannot keep the one it is handed, nor give it back. So outside
`door.rs` a new public `&mut` method of `Router` that
changes the tabs or the layout and does not end with the panes
kept does not build: there is no way to write it. Two things the
door does not hold. Inside `door.rs` a new `&mut self` method of
`Door` beside `tick` would build and skip the keep: a
thing for the clock to do that can change a tab or the
panes' room does not go there, but is handed a `Handed` and goes
through `change`. And the cell is not behind the door: it changes
in the engine, which tells the renderer a new scale
(`set_scale`, in `engine.rs`) and then hands the router the
same input, so the keep that follows reads the new cell. The
engine's order holds that, and the walk (below).
`router.rs` routes and no more: the `Router`, its public
methods, each one call through the door, and the
first switch (`switch`, which `Router::input` hands on to:
what kind of input this is). Each kind of input is then
handed to a file under `router/`, which says where it goes
next:
`keys.rs` (a key is what the keymap says it is, a match with no
catch-all: an action, the rest of a chord, which goes nowhere,
as typed it would reach a shell, or typing; `typing` first works
out who has the keys, `typist`: the sidebar while it says it has
them, else the pane in focus of the tab in front, and
nobody once the last tab has closed. It is worked out each time
and never kept. What is typed is handed to that one alone, never
tried at each in turn: what a place gives back is whether what is
shown changed, not whether it took the key. What an input method
sends, `composing` and `composed`, is typing, goes where
a key that types does and never to the keymap), `actions.rs` (the switch on
`Action`), `paste.rs` (what the clipboard holds, read and sent
where typing goes; below), `pointer.rs` (a move, a press by what is under the
pointer, what holds it and what it is drawn as), `wheel.rs` (a
turn of the wheel, by what is under the pointer; below), `news.rs` (the
switch on `News`, what another thread told), `panes.rs` (what
fills the panes kept in step with the mux, and what becomes of a
pane whose shell could not be started, or has ended) and
`scene.rs`
(the views built for one draw or one hit, and the room the panes
lie in), `rail.rs` (whether a rail is pointed at; below),
`clock.rs` (what the clock alone changes; above) and
`window.rs` (the window gaining the keyboard, or
losing it). Two more are no kind of input, and are what the others
end in: `way_out.rs`, the way out (`quit`), and `refusal.rs`, a
thing refused (`refuse`, and its half that only shows, `show`).
They are functions there and no methods of `State`, as they are
the event side's and not data: a refusal is a line in the log,
and the way out is where Flux will ask first. `panes.rs` is no
switch either: it holds a rule, the one rule kept under
`router/`. The rule is the state's and no part's: it
joins the mux, what fills the panes, the notices and the way
out, and no one of them knows the others. Those files hold plain
functions
that are handed the state (`pointer::moved(state, ..)`), not
`impl` blocks of either type, so clippy's
`multiple_inherent_impl` has no exception. `State`'s fields are
`pub(super)`: `router.rs` and the files under `router/`
can read them, to change them a file must have been handed the
`&mut State` that only the door gives, and nothing outside the
router can so much as name `State`. What another
file calls is `pub(super)`, the rest private, and the public
methods that belong to one of them (`run`, `pick`, `hear`,
`draw_list`, `pointer_shape`, `caret_area`) are one call in
`router.rs` that hands on.
Errors are handled at the highest level that can; then comes a
switch, and each branch hands on to a function or a type in a
file of its own, and the same again at each further switch, so
no file grows monstrous (Matt, 2026-12-22). A new area adds one
field to `State`, a type of its own with private fields, and an
arm of a switch is one call (Claude's, not yet read by Matt).
The engine loads the theme at start: the one
`[theme] name` names, else the default; one that cannot be loaded
is said in the log, and the default stands in. `[font]` goes two
ways at start (`terminal_font.rs`): the renderer is told the
family and the line height when it is made, and the rest is one
`Font` (the size, `Weight::Bold` for bold, `Slant::Italic` for
italic). That font, `[theme] bold_is_bright` and `[cursor]
style` are made into
one value there, once (`terminal_font::style`, a `flux-views`
`TerminalStyle`): all the settings say of how the terminal's
text is drawn. The state is handed it when it is made
(`StateStart.terminal`) and it has one home, `Contents`, which
reads the font's size from it for a shell's cells and hands it
whole to the views with each draw (`Context.terminal`). `State`
has no field for any part of it, so the next setting of the
kind is a field of the one value and goes the same road with no
line changed on it. `[scrollback] lines` reaches a terminal in
two stretches. The state is handed the count when it is made
(`StateStart.scrollback_lines`, a `usize`;
`terminal_font::scrollback_lines` is the one place the engine
turns the settings' number into it), and `Contents` keeps it
beside the style. Where a shell is started, `Contents` makes
what its terminal is made with, one value, a `flux-terminal`
`TerminalSetup`: the palette of the theme the keep was lent
(`Theme::palette`) and that count. From there `ShellStart`, the
maker, the session and `Terminal::new` carry the one thing, so
what a terminal comes to be made with later is a field of the
value and changes no line on that stretch. The colors are not
on the first stretch at all: the theme has one home, the
state's. (The two stretches, and the one value on the second,
are Claude's, not yet read by Matt.) A test at the foot of
`terminal_font.rs` holds
the default settings' count to the one `TerminalSetup::new`
has, so a test that makes a terminal of a palette alone has
the default settings'. Nothing changes the count while Flux
runs. The engine asks
the renderer for its cell once at start, so that the log names
the font and its cell (the renderer's own line has the pixels and
the family really used). `[window]`'s
padding goes one way: the
state is handed it when it is made (`StateStart.padding`) and
makes its `MainArea` with it, which keeps it; `State` has no
field for it. Every room the engine asks the views for
(`scene::panes_room`: for a split, a dragged gap, the focus's
arrows and the shells' sizes) is already inside it, so no file
of the engine works the padding in. The stand-in state of the
engine's tests has none, so their rooms are the main area's; the
tests of the padding (`padding.rs`) set their own.
What fills a pane is kept by the pane's id in `Contents`
(`contents.rs`), one field of `State`, with private fields: one
map from a `PaneId` to a `PaneContent`, the terminal's style
(a `TerminalStyle`, for its font's cell), how many lines of
scrollback each shell keeps,
and who makes a shell. It keeps no color: the theme has one
home, `State`'s `theme`, and a keep is lent it each time. What a
keep is handed with the tabs and their room is one value with a
name for each thing (`KeepWith` in `contents.rs`: `text`, who
measures; `pixels`, who says the cell in pixels; `theme`; and
`has_keyboard`, the pane that has the keyboard, if one has), made
in `router/panes.rs` at each keep, so one thing more for a keep
is a field there. A shell is started with a `TerminalSetup` of
the theme's palette (`Theme::palette`) and the count of lines,
which is made of the theme lent where a
tab has a pane to fill, and not at each keep. So a theme
changed later is one assignment behind the door, and the next
shell has it. Nothing changes a theme while Flux runs: the step
that does adds only the telling of each shell that runs,
through a new method of `EngineShell`, as a size is told.
A `PaneContent` (`pane_content.rs`) is
what fills one pane, with private fields: what it holds
(`Fills`), the size that was last told (a `flux-math`
`TerminalSize`, so the same cells with other pixels is another
size), whether it was last
told its pane is on screen, and the last frame it gave: what
every pane has. `Fills` (`fills.rs`) is a shell or the reason
there is none, and has a method for each thing that turns on
which (`tell`, `show`, `take`, `type_in`, `scroll`, `ended`), so
`PaneContent` matches on neither and a new thing to ask is one
method there. What only a pane with a shell has is one value,
a `PaneShell` (`pane_shell.rs`): the shell, whether it has
ended, what its program last asked for (`Latest`'s `modes`,
kept at each take), and two things of the wheel (below): the
part of a row carried toward an arrow, and whether the wheel
has turned its view. A `PaneContent`
is made from a `ShellStart` with its first frame (`start`),
tells its shell a size only when that is not the size it has and
then takes the frame again (`tell`), tells it whether its pane
is on screen only when that has changed, taking what it has at
once when the pane is shown again (`show`), takes what is new
when asked (`take`) and gives its frame (`frame`).
A shell owes a frame at the first take and at the take after a
new size in cells. One that gives
none is an error in the log, said by `PaneShell` (`start`,
`resize`), which knows it is a shell and which pane's:
`PaneContent` says nothing. A size that differs from the last
in a cell's pixels alone changes no row, so no frame is owed
for it: `PaneContent::tell` hands down the size the shell had
with the new one (`Fills::tell`, `PaneShell::resize`), and the
error is said only where the cells differ. A real shell gives
none then (`flux-terminal`), and a frame given all the same is
kept. What `tell` gives back says two things apart
(`Telling`): whether the content was told, and whether a frame
came of it. A reason too is as it was with the cells it had.
At the start the pane is drawn
empty, and after a new size it keeps the frame it had.
So a pane that has content has a frame, there is no second map
to keep in step with the first, and what a pane comes to have
besides (a title) is a field
of `PaneShell`; where its view is scrolled to is its shell's
own, in its terminal, and no field here; its input box will be a type of its own that
`PaneShell` owns. A `Latest` is taken apart in one function,
`PaneShell::take`, which names every field: one it gains stops
the build there, so nothing a shell gives once is dropped
unseen. A shell
that says it has ended is noted there, and the end is said once,
at info, by the pane's id (`shell_ended`). Nothing is closed
there, as a take may come at any moment: `PaneShell` says
`ended` to whoever asks, and the pane is closed where the panes
are kept (below).
What is typed to a pane is one message, `Typing` (`typing.rs`):
a key with the modifiers held and the keyboard it was typed on,
text an input method made,
text it is still putting together, or a paste (`Pasted`, text
or files as they were copied, whose `Debug` prints none of it,
not its length).
The router (`keys.rs`) hands it to `Contents::type_in` for
the pane, and one
method a layer (`type_in`) carries it down to what fills the
pane. The answer comes back up from there, a `Typed`: whether
what is drawn changed, and what became of what was typed
(`Outcome`, below, "Paste"), which only a paste's
sender reads. `Contents` says no itself only for a pane nothing
fills. The router knows no key's bytes, not Enter's.
`PaneShell::type_in` matches on the message with every kind
named. A key asks `flux-keys`' `key_bytes` with the keyboard
that came with it and what the program asked
(`read`, which names every field of `Modes`, makes of them
what a key is turned into bytes by, where the wheel goes,
whether a paste goes in its marks and whether the program is
told of the keyboard, and holds the
Kitty protocol's three off until T6c), and sends what it gives;
a key that gives none sends nothing. The keyboard is a value
handed in where the state is made (`StateStart.keyboard`), kept
by the state beside the keymap, and put in each key's message
by the router (`keys.rs`): no pane keeps a copy, and nothing
under the router names the platform, so a test hands a router
either platform's (`tests/flux_engine_tests/keyboard.rs`). Text
an input method made
goes as its UTF-8, and is never Alt, whatever is held. A paste
first asks the shell what it has, then asks `flux-keys`'
`paste_bytes` with whether the program asks for marks, and is
one send (below, "Paste"). Text still being composed is not a
pane's to show yet and sends nothing: its arm there
is where the step that draws it at a pane's cursor will. No
state is kept of it, so a method that never says it has ended
cannot leave a pane deaf; that a key the method took is not
also a key input is the window's contract (`flux-window`). A
reason takes no key, and says nothing. A shell that has ended is
not held back from: its pane is closed in the change that
learns of the end, so nothing is typed to it after, and what a
session is sent once its writing has ended it drops by itself.
Nothing on this path is in the log,
at any level, not a count. A key sent changes nothing drawn by
itself: the shell's echo comes back as news. One thing typed
does: whatever is sent a program as typed finds its pane's
view at rest, as in the old Flux, where typing went back to
the newest line (`PaneShell::typed`: a key that sends bytes,
text an input method made, and a paste; what sends nothing
leaves the view where it is). So where the wheel has turned the view
since it was last put at rest, the shell is told to rest
before the bytes are sent, and then asked what it has, and
`type_in` gives back the frame, one method a layer as the
answer always went: the pane is drawn at rest in the frame of
the key that did it. Where no wheel has turned it, a key asks
its shell nothing, as before: `PaneShell` keeps that one fact
(`wheel_turned`), which is not whether the view is away from
its rest, as only the shell knows that; a view the wheel
brought back down is told to rest once more, which moves
nothing. (That any typing rests the view is the old Flux's
rule, ported; that it is kept as a flag and not asked of the
shell at every key is Claude's, not yet read by Matt.) A pane
typed to
that nothing fills is an error in the log, once a pane, without
what was typed.
A turn of the wheel (`Input::Wheel`) goes to what is under the
pointer, by what the views say is there (`router/wheel.rs`,
`turned`, a match on the `Hit` with every kind named): a pane
takes it, whichever pane has the focus, and the focus stays
where it is, as the design says; a button, the sidebar, a gap
and nothing at all ignore it, and while a part holds the
pointer nothing is under it. The router only routes. What a
turn comes to is one message, a `Scrolling` (`scrolling.rs`:
how far in rows, a `flux-math` `RowsUp`, and the keyboard, as
a key's message has it), and `Scrolling::of` is the one place
that says how far: a wheel that
says how far it moved, in points (`Wheel::Distance`, a
trackpad), goes that far, its points over the cell's height,
so a part of a row at a time, and nowhere over a cell of no
height; one that counts notches
(`Wheel::Lines`) goes `ROWS_A_NOTCH` rows a notch, which is 1,
the old Flux's figure. The sign is the window's own, kept: more
than none is what is on screen going down, the wheel turned
up, which shows older lines. Only up and down scroll: a turn
of none, a swipe sideways, is no `Scrolling` at all, so it is
handed to nobody, no shell is asked anything for it, and no
view is noted as turned. The message is handed to
`Contents::scroll` for the pane and carried down by one method
a layer (`scroll`), as what is typed is; the frame comes back
up the same way, and what is drawn changed only where a frame
came and the pane is on screen. A pane scrolled that nothing
fills is an error in the log, once a pane.
What becomes of it is `PaneShell`'s to say, by what the
program asks at that moment (`read`, a match on the screen in
front, the mouse reports and the alternate scroll, with a
`WheelGoes` for each of the four). It first asks the shell
what it has, a take, and goes by the modes that take gave and
not by those of the last news: a wheel goes on turning a
moment after the hand has left it, and a turn that lands once
`less` has gone and before news of that is handled would else
send arrows to the shell's prompt. What that take found
written is drawn with the wheel's own frame, or in its place
where the wheel moved nothing. With the main screen in front the shell
is told to scroll (`EngineShell::scroll`) and asked what it
has: the view goes through the lines kept, whatever the
program asked of the mouse, and no byte is sent. With the
alternate screen in front there is nothing to scroll through.
A program that asked to be told of the mouse is sent nothing
yet: the arm is empty, and the step that reports the mouse
(T6b) sends a wheel report from it; the old Flux sent one.
Else, where the alternate scroll is on, which it is until a
program says otherwise, the wheel is the arrows that move such
a program (`less`, `man`), the old Flux's rule: an arrow for
each whole row, up for a wheel turned up, each made by
`flux-keys`' `key_bytes` from an arrow key and what the
program asked, so in the form it asked its cursor keys in
(`ESC O A` or `ESC [ A`). `WheelArrows` (`wheel_arrows.rs`)
holds the part of a row left over and adds it to the next
turn, so a trackpad's slow turn still comes to an arrow; it is
forgotten at a wheel that is not sent as arrows. One turn is
sent as 1,000 arrows at most (`MOST_WHEEL_ARROWS`). Else the
wheel is nothing. (A row a notch, that mouse reports change
nothing on the main screen, the empty arm, and the most arrows
a turn are Claude's, not yet read by Matt.)
A shell is
met at a trait (`shell.rs`), `EngineShell`: it is told its size
(`resize`, a `TerminalSize`: its cells and one cell's pixels, in
one telling), told whether its pane is on screen (`show`:
shown from its making, and one not shown need not wake the
engine for each change), asked what it has (`latest`, one
call that gives one value, `flux-paneframe`'s `Latest`, whose
frame is none where nothing is new), sent bytes for its
program (`send`: queued, and it never waits; it says what
became of them, the engine's own `Sent`, `Taken` or `Refused`,
made of the session's in `shell_sessions.rs`), told to move its
pane's view some rows through what its program wrote
(`scroll`, a `RowsUp`) and told to put the view back at rest
(`rest`): the take after either gives the frame, where the
view moved. What is read of a
shell is a field of `Latest`; only what is written to one is a
method. Who
makes one
is a second trait, `MakeShell`, boxed and handed to the state
when it is made (`StateStart`), and it is handed a `ShellStart`:
the pane's id, its folder, its size, a `TerminalSize`, and what
its terminal is made with (`setup`, the `TerminalSetup`, lent):
the colors its program is answered with when it
asks what a color is and how many lines of scrollback it
keeps, which go from the keep to the maker, the
session and its terminal, as its size does. An
answer itself never passes through the engine: it goes from a
shell's terminal to its own program. It
gives the shell or a
`NoShell`, the engine's own error, which says only that no shell
could be started and keeps whatever failed as its cause: the
engine says the causes on screen and knows none of the ways a
start can fail. No place that opens or
closes a pane (the start, a new tab, a split, a closed tab, a
closed pane) makes or drops a shell. `Contents::keep` does both,
from what the mux then holds, and sizes them. First it fills
each pane that has nothing and drops what filled a pane that is
gone. Then, if every pane has something, it tells each pane
whether it is on screen, which is whether its tab is in front,
and each pane of the tab in front what its place now holds
(`MainArea::grid_sizes`), with the cell's pixels. The views'
rule gives cells, as before, and `keep` joins the pixels on
(`ScreenCell` in `contents.rs`, its fields named for their
units: `points`, asked of the `Measure`, and `pixels`, asked of
the `CellPixels`, each once a keep at the size of the
terminal's font). The pixels go on as
they came: the engine works nothing out from them and never
makes them from points. A shell is told only on a
change, of its cells or of a cell's pixels, and both in one
telling: a window moved to a screen of another scale tells each
shell on screen once, though its cells be the same. What `keep`
says changed is what a pane shows, a frame that came: a telling
of other pixels alone is none, and asks for no frame to be
drawn (the new scale's own input does that). A tab
behind is told its size when it next comes in
front. Where a pane could not be filled, or a pane's shell is
known by then to have ended, no shell is told
anything in that `keep`: the pane is about to be closed, and a
program beside it would be told half its room and then the whole
again, by a signal each, for a split that never came to be. The
`keep` after tells them. Last, `keep` hands back each pane
whose shell has ended (`Kept`'s `ended`, in the mux's order). It
asks that of what fills each pane, after the telling, and notes
it nowhere else, so an end is handed back wherever it was
found: at news of the shell before the `keep`, at the take a
paste asks first, or in the `keep`, at a
new shell's first take, at the take after a new size, at the
take of a pane shown again, or at the take before a pane's
program is told of the keyboard. Whoever is handed either list owes
for each pane what takes it off the list, and then a keep
again: a pane that could not be filled is closed, or has the
reason said in it; a pane whose shell has ended is closed.
Until then no shell is told anything.
Only the tab in front is laid out to be sized: of a tab behind
`keep` asks
its panes' ids (`Tab::pane_ids`), and lays it out only if one of
them has nothing yet, to start that pane's shell at the size it
would have in front (no action opens a pane behind today; a
saved layout will); such a shell is told at once that it is not
shown.
A pane's shell wakes the engine through a wake of its own, made
where the maker is (`wake_of` in `engine.rs`, so the messenger
knows no kind of news): it tells `News::Shell` with the
pane's id, and so wakes the loop. `Router::hear` hands that
to `router/news.rs`, and `Contents::take` takes what the
pane's
shell has, on screen or not, and keeps the frame: a wake is
always answered by a take, as `flux-shellsession` asks. It says
what is drawn changed only if there was a frame and the pane is
on screen. News of a pane that is gone is nothing, said at
debug: a closed pane's shell may wake once more as it ends.
A shell that could not be started is not `keep`'s to act on, as
the mux is not its to change: `keep` hands back each pane it
could not fill, with why (`Kept`, `Unfilled`).
`router/panes.rs`
closes the pane by its id (`Mux::close_pane_by_id`), says why in
a warning notice, the error's own words cause by cause, through
`refusal::refuse`, so it is in the log once, and keeps the panes
once more, as a closed pane changes the room of the rest. A
pane that could not be filled is acted on after the first keep
and at no other, as this is
the thread that draws and each try starts a process.
A start that failed leaves the person where they were, as a
split or a tab refused does: the tab that was in front and the
pane that had the focus are put back (`Mux::put_back`). Closed
the mux's way alone, a split's pane would hand the focus to the
pane after it, and a new tab's would leave the last tab in
front. Where they were is kept by `Contents` (`was`): the tab in
front and its pane in focus at the last `keep` that told the
shells (every pane was filled then, and no shell was known to
have ended, though one may have said so in that telling), which
is before whatever opened the pane. It is
there, and no field of `State`, as only `Contents` knows when
that was. A tab or a pane gone meanwhile is not put
back, and the mux's own rule stands.
One pane is not closed: the only pane there is
(`Mux::holds_one_pane`), which would take Flux with it, unsaid. It stays, and
shows the reason where its shell would be (`reason.rs`, a
`Reason`: the error and each cause a line, laid out again at
each new size), which is a warning in the log, once. Such a pane
has no shell: what fills a pane is a shell or a reason (`Fills`),
and it is closed as any pane is. No shell is tried for it
again, and it has none to end.
A pane whose shell has ended is closed by the same rule in
`router/panes.rs`, as the old Flux closed it: by its id, the
mux's way alone (its room goes to the other side of its split,
the focus moves only if it was that pane's, and a tab's only
pane takes its tab with it, a tab behind as one in front), with
nothing said on screen, as whoever typed `exit` needs no
telling. The last pane of the last tab takes Flux with it,
through `way_out::quit`: a first shell that ended before anyone
looked quits from the start, as in the old Flux. A new pane
whose shell had ended by its first take is closed the same way,
and the person is not put back where they were, as they are for
a pane with no shell: an end before the first take and one a
moment after it are one race, and where the focus goes does not
turn on who won it.
The rule reads as rounds (`keep` in `router/panes.rs`). The
panes are kept, and most often that is all. Where that keep
hands panes back, the first round closes those whose shells
ended, then acts on those with no shell, and keeps again. The
ended go first, so that a pane with no shell is asked whether it
is the only pane once the others are gone, and stays to say why
if it is (no action opens two panes at once today; a saved
layout will, and no test of `Router` can open two). The keep
that ends a round may hand back another pane: one told its new
size, or shown again as its tab comes in front, is asked what
it has, and may say then that its shell has ended too, with the
news of it still on its way. What a round came to is a `Round`,
which `Kept::after_closing` says of the keep and the panes that
were closed before it, a pure decision (`kept.rs`, which holds
what a keep hands back, `Kept`, `Unfilled` and `Round`, and
nothing else):
`Settled`, nothing is handed back; `More`, with the panes to
close in the next round, only where every pane that was closed
is gone; or `Stuck`, and no round follows. It is stuck where a
pane that was closed is handed back again, or a pane is handed
back with nothing in it, which a later keep would start a
process for once more. Each is an error in the log, and so are
the panes whose shells ended that stay open with it, until the
next change's first keep hands them back. Neither can come of
the mux as it is, so both are tested with made-up values, at
the foot of `kept.rs`. As `More` is given only where the
closed are gone and no keep opens a pane, there are never more
rounds than there were panes: a change is one keep, two where a
shell ended or did not start, and one more for each time the
keep after a closing found another end. Nothing learned
outside a change closes a pane: the take at news of a shell
only notes the end, inside the change, and the keep that ends
every change acts on it.
`Contents::keep` is called from one function, `keep_once` in
`router/panes.rs`, which only that file's `keep` calls, and
`keep` is called by the door alone: when the
state is made, and at the end of every change. Every public
method of `Router` that can change the tabs, the layout or
the cell (`resize`, `input`, `pick`, `hear`, `run`) makes its
change through the door, having no other way to the state, so
each ends with the panes kept, as `new` does: all of them but
`tick`, which only takes a notice down and moves a rail on, by the
clock's way in.
So a new way to open a pane or to move an edge needs no line for
its shell, and the compiler holds a new public `&mut` method
that changes the tabs or the layout to ending there. What it
would not stop, three tests that read the source hold
(`tests/flux_engine_tests/seam.rs`): that only the door's file
makes a `State` (`State::new` is named nowhere else, and a
`State` has no `Default` and no `Clone`), that the door's one
field is private to its file, and that the router's one
field is the door. Two more there hold where the cell's pixels
go: `CellPixels` is named by `parts.rs`, `handed.rs` and
`contents.rs` and no other file, and `cell_pixels` by
`contents.rs` alone; and no file of the router names pixels at
all but `router/panes.rs`, in the one line that hands
`Handed`'s `pixels` to the keep, as a field of what it is
handed. So a file that lays out, hits
or draws does not come to read pixels unnoticed.
That the keep then does its job after every kind of call, one
handed a new cell among them, is held
by the walk (`tests/flux_engine_tests/shells_walk.rs`), which
calls every public
`&mut` method of `Router`, with an input of every kind, in a
random order, and checks after each call that every pane has its
one shell, each pane on screen the size its place holds with
the cell's pixels of the screen of the moment (its scale inputs
move it among four made-up screens, two of them the same cell
in points and other pixels, so some tellings are of new pixels
alone, which it counts; and as the dice make that move from 4
times to 19 in a walk, by the seed, it is also moved between
those two every hundred steps, whatever the dice), and
each shell the word of whether it is on screen; a
new method, a new kind of `Input` and a new kind of `News` is
added to it. It checks too that what an input types is sent to
the pane that had the focus and to no other, that nothing but
an input sends a shell anything, and that keys did reach
shells, and text an input method made, each counted by the kind
of input that sent it. It moves the pointer and turns the wheel
too, and checks that a turn of the wheel sends no shell
anything (every shell of a walk is on its main screen),
scrolls the pane under the pointer and no other, whichever
has the focus, and that nothing but a wheel scrolls a pane;
that a view the wheel turned is put at rest by the first thing
typed to its pane, and no view by anything else; and that
nothing outside an input scrolls or rests one. It counts the
turns that scrolled a pane and the views put at rest. It
pastes, by each of the three ways an action is run, with a
stand-in clipboard that holds a line: what is pasted is sent
whole, in one send, its line end a return, to the pane that had
the keys and to no other, or goes into the search field while that has them and
to no shell; it counts both. Now and
then in the walk no shell can be started,
for a while, and a pane opened then must be closed again. And
now and then a shell ends by itself, with news of it at once or
with that news still on its way: after each call no pane is
open whose shell has said it ended, and the walk counts the
ends found each way, at news and by another take.
`Contents` is the views' `Frames`. As `keep` fills every pane
before anything is drawn, a pane asked for that nothing fills is
a way of changing the tabs that did not end in `keep`: it is an
error in the log, once a pane, and the pane is drawn empty.
`Router::resize` is the window's new size, which the engine
hands
on before it draws inside a resize, so the frame that goes up
with the new size shows each shell at its new size.
The maker Flux runs with is `ShellSessions`
(`shell_sessions.rs`): each pane's shell is a
`flux-shellsession` `ShellSession`, which is the engine's
`EngineShell` as it is (the `impl` is in that file; a new size
the shell could not be told is an error in the log, whole, and
the pane goes on drawing). It is made in `Engine::start`, where
the `Messenger` is, and handed what it needs then: the shell to
start (`ShellToStart`: the program and whether it is a login
shell), the home folder, what the shells' marks need, and who
makes a pane's wake. It reads no environment. `make` turns a
`ShellStart` into a `flux-shell` `Launch` and starts a session,
which it hands the start's size and a copy of its setup, with the
shell's nonce in it where the shell signs marks.
What a shell's marks need is `MarkedShells` (`marked_shells.rs`;
all of it is Claude's, not yet read by Matt). There is one only
where `flux-shell` has a script for the shell every pane starts:
`run` makes it (`MarkedShells::of`), and hands it the `ZDOTDIR` it
read. Making it writes the script files under `shell` in the state
folder. If one cannot be written that is one warning with its
cause, and each shell's start tries again. Folders of older
scripts are left there, as an older Flux may still be running.
For each shell (`for_one_shell`) the files are looked
at again and put right if they are gone or changed, as a zsh whose
files are gone reads none of the person's own. That is on the
thread that draws, beside the fork: a tenth of a millisecond with
the nonce where nothing is wrong, and some 16 where both files
must be written (measured once, on a Mac). Files that go
between that look and zsh's own reading are not guarded against.
Then a new nonce is made, 16 bytes of `/dev/urandom`. Either
failing is a warning, and that one shell is plain.
The two ends cannot have two nonces: `SignedStart` holds the one,
in a field private to its file, and it leaves by one function
(`ready`), which gives the launch that hands it to the shell and
the `TerminalSetup` that hands it to the terminal, together. A
plain shell's terminal is made with none. The disk and the random
source are met at a private trait, `Supplies`, for the tests.
What the launch says the terminal is (`TERM`, `COLORTERM`) is no
choice handed in: the maker names the session's two constants.
A shell whose folder is gone (the session's `NoFolder`) starts
in the home folder, the old Flux's rule, with a warning in the
log; the old Flux also said so in a notice, which is not ported.
The pane is still called by the folder that is gone. Any other
failure, or the home folder gone too, is a `NoShell`. The fall
back is tested with a function in the session's place that
opens no PTY.
`TestCards` (`test_card.rs`) is a maker Flux itself never uses:
it is what the tests and the `picture` example fill a pane with,
where no shell may be started, and it is public in the engine,
and not in a crate for tests, as it is the engine's two traits
it stands in for. Its shell shows a fixed screen, a ruler along the first
row with a figure at every tenth column, the rows numbered down
the left, and in the middle the screen's size (`80 x 24`) over
the pane's folder. Its cursor is on the last figure of that
size, so a block has a character under it, and a card too small
for the line has none. Under those, where it has the rows: a figure
for each of the sixteen colors, written in that color; sixteen
blank cells, each on one of the sixteen; `bold`, `italic`,
`dim` and `inverse`, each word written with its mark; and, of
the 256 past the sixteen, blank cells on the cube's six levels
of red, then of green, then of blue, each from black, a plain
blank, and blank cells on the 24 grays. A line is
written no further left than past its row's number, so every
row of a narrow card still has something written on it. The
tests wrap it in a maker that
notes each shell made, told a size, shown or hidden, sent bytes,
scrolled, put at rest
and dropped, that can be told to start none, and whose shells a
test ends, then or before their first take (`fakes.rs`). A
shell with no thread and no lock is `flux-terminal`'s `Terminal`
behind `EngineShell`, a dozen lines kept where they are used and
not in the library: in the tests (`terminals.rs`, which feed one
bytes and read the cells drawn, their colors and the fills
behind them, and that a hundred lines in a pane of 35 rows are
drawn ten lines further back once the window is ten rows
taller, from the lines the terminal keeps; and `fakes.rs`' `Desk`, whose
terminals a test goes on feeding once the state holds them, as
a shell's thread would, which notes what each is sent and
what each answered its program, and whose shells a test has
refuse what they are sent:
`shell_news.rs`, `shell_ends.rs`, `typing.rs`, `cursor.rs`,
`colors.rs`, `wheel.rs`, `paste.rs` and `focus_reports.rs`
use it)
and in the `picture` example.
The engine names `flux-terminal` for the one value, the
`TerminalSetup`, and for nothing else outside its tests and
the example.
A pointer
move redraws only when the hit under it that shows the pointer has
changed, which is when a mark or a tooltip comes or goes. A drag
is held by the part it began on: while the sidebar holds the
pointer, the router hands it every move and asks nothing what is
under the pointer, so no row is marked and no tooltip shown;
the button's release, or the window losing the keyboard, lets go.
A gap between panes is held the same way by the main area.
Whether the window has the keyboard is a field of `State`
(`window_has_keyboard`), the one thing the state keeps of the
window besides its shape: `FocusGained` and `FocusLost` set it
(`router/window.rs`, `gained_keyboard` and `lost_keyboard`),
and either is a change to what is drawn only where it is news,
so the engine asks for a frame when the window gains the
keyboard or loses it and not when it is told the same twice. A
window in front need not have the keyboard, so the fact is
named for the keyboard. It starts as having it: a window opens
with the keyboard, and one that opened without and was never
told so draws a cursor as if typed at, which is less wrong
than a window with the keyboard that draws none to type at
(Claude's, not yet read by Matt). Which pane has the keyboard
is said once, by one function beside `typist`
(`keys::has_keyboard`): the pane a key typed now would go to,
where that is a pane, while the window has the keyboard. With
each draw and each hit the views are handed that one fact
(`Context.has_keyboard`), so a pane's cursor is drawn solid only where typing
goes: not in a pane without the focus, not while the sidebar's
search has the keys, and nowhere while the window has not the
keyboard. The old Flux drew a cursor only in the pane with the
focus, and the same whether or not its window had the
keyboard. The search field's own caret does not change when the
window loses the keyboard: that is not built.
That same fact is what a program is told of the keyboard, where
it asked (mode 1004, `Modes`' `focus_reports`). The old Flux
sent no such report: this is the design's rule
(`shell-design-research/keys.md`: when "window focused and pane
focused" changes). A pane has
the keyboard as `keys::has_keyboard` says, which is when its
cursor is drawn solid. `Contents` keeps which pane was last
told it has the keyboard (`told_it_has_keyboard`), and each
keep is handed who has it now (`KeepWith`'s `has_keyboard`):
in a keep that tells the shells, where
that is another pane than the last, the one that had it is told
it lost it and the one that has it that it gained it, by a
method of its own a layer (`report_keyboard`, a `flux-keys`
`KeyboardReport`, down
`PaneContent`, `Fills` and `PaneShell`). `PaneShell` first
asks its shell what it has, a take, and sends
`keyboard_report_bytes` only where the program asks at that
moment: by the modes of the last take, a program that asked
just before the window lost the keyboard, with news of that
still on its way, would be told nothing. What that take found
written is kept and drawn. It may also find the shell ended,
which is why the telling is in the keep, before the keep asks
which shells have ended: the pane is closed in that change, as
at any take, and such a shell is told nothing.
So the window losing the keyboard tells the one pane typed at
and no pane beside it, which was told when the focus left it;
the focus moving between panes or tabs, and the sidebar's
search taking the keys and giving them back, tell as the
window does; and no place that moves the focus says so. A pane
that has closed is told nothing. A report is no typing: it
goes by no `Typing`, rests no view, and one refused is the
log's alone. A program is told nothing at the moment it asks.
(That a pane's own focus tells its program, as the window's
does, that it is told where the panes are kept, that its shell
is asked first, and that asking is answered nothing are
Claude's, not yet read by Matt.)
Each part keeps its own hold, and `held` in `pointer.rs` is the
one place that asks them all (`Held`: the sidebar's edge, or a
gap), so a new thing to hold is a new arm the compiler asks for.
A gap whose
pane closed is let go by the next move, and that move redraws if
the pointer came free onto something that shows it.
`router/rail.rs` says when a rail is pointed at: while the pointer
is on it and no part holds the pointer, as in the old Flux. So a gap
dragged across a rail does not open it, and one let go there does; a
pointer that leaves the window closes it; a press on a tab selects it
and the rail stays until the pointer leaves; and the window losing
the keyboard changes nothing (the last is Claude's, not yet read by
Matt). Cmd+B hides an open rail at once, and Cmd+Shift+B makes it the
full panel.
`Router::pointer_shape` says what the pointer is drawn as,
and the engine tells the window when that changes.
`Router::caret_area`
says where the caret of whatever has the keys is drawn, which is
the views' to say, and the engine tells the window that too when
it changes (`EngineWindow::set_caret_area`); with no caret the
window keeps the last it was told, so one that comes back where
it was is not told again. The text being composed is the text
field's own state: `State` holds none of it. A chord goes to the
keymap first whatever is being composed, and runs. `Saved` (`saved.rs`)
knows what the settings file holds of the settings Flux itself
changes: after each input the engine hands it the sidebar's width
at rest (none while the edge is held), and it asks for the width
to be saved when it differs from the file's, once. Whatever
changes a setting need not say so. It reaches the file through a
trait (`Settings`, which `flux-config`'s `SettingsFile`
implements), so its rule is tested with a stand-in. What became
of a write is said in the log from the writing thread
(`settings.rs`), and one that was not made, a file that is not
there among them, is also told to the engine, which says it on
screen: a warning notice, `[sidebar] width = 300 is not saved`
and each cause after it. It is in the log once, the writing
thread's line at the level that thread judged. It is not tried
again, and the
change holds until Flux closes. No hover is kept: the mark is
worked out from the pointer and the layout as they are, so it
cannot point at a row that has gone. The router takes
the `Measure` with each input and each draw, as the layout a click
lands on is the one drawn; the engine hands it the renderer. What
the engine hands with a call is one value, `Handed` (`handed.rs`):
the measurer, who says the terminal's cell in pixels (`pixels`,
a `&dyn CellPixels`, read only where the panes are kept) and the
moment today, so one thing more to hand is a
field there and no signature changes. The engine hands the
renderer as both the first two, so the cell in points and the
cell in pixels are of one scale: one function in `engine.rs`
(`handed`) makes every `Handed` the engine hands, from the one
renderer. `Router::new` and
`resize`
are handed one too: either may open a pane whose shell does not
start, and the notice that says so needs the moment. So are
`pointer_shape` and `caret_area`, as where a rail is turns on the
moment. The clock's two take the moment alone. Every way
to do something ends in `actions::run`, as
`Router::run(Action)` does: a key (through the
`flux-keys` `Keymap` the state owns, so remapping is handing it
another), a button, a line of the menu bar
(`Router::pick`), and
later the command palette. The system may send one press of a
chord that is also a menu line's key as the key, as the menu's
pick, or as both: `MenuLink` (`menu_link.rs`, the old Flux's)
keeps the last action each ran and when, and each asks it first,
so the action runs once (two within 30 milliseconds are one
press). A
press on anything else goes to its part (`press` in
`pointer.rs`). A key
goes to the keymap first: a chord's action runs whatever has the
keys, and only a key that is no chord's is typing, which goes to the
sidebar's search field while it has them, and else to the shell
of the pane in focus, as in a plain terminal, until a pane has
an input box. A press on the field
gives it the keys; Escape, a press anywhere else, hiding the
sidebar or making it a rail takes them away, and what was typed stays. Nothing is
searched yet: that waits for groups.
Paste (`router/paste.rs`) reads the clipboard, hands what it
holds to whoever has the keys, and says on screen what came of
it; it holds no rule about a taker. The clipboard is
met at a trait (`clipboard.rs`, `EngineClipboard`: `read`, which
gives `flux-clipboard`'s `Held` or its error, values a test
makes), boxed and handed in where the state is made
(`StateStart.clipboard`), as the maker of shells is: the engine
hands the real `Clipboard`, a test a stand-in that holds what
the test put on it (`fakes.rs`, `Board`), and the `picture`
example one of its own that holds nothing. The clipboard is
read on the thread that draws, when the action runs. That
breaks "Work that waits on something outside Flux is not done
on the thread that draws": a read waits on the program that
owns what was copied. The reason: what is pasted must be what
the clipboard held at the press, the read is most often the
system's own short call, and the old Flux read it so. What it
can cost: a Mac sets no limit on how long that program may
take to answer, and on X11 the library waits up to 4 seconds a
read, of up to three reads, with no frame drawn and no key
taken meanwhile. It is an exception, Claude's, for Matt to
rule on; not yet read by him. What was read travels as it was
copied: `Typing::Paste` holds a `Pasted`, text or files
(`Pasted::Text`, `Pasted::Files`, whose `Debug` prints neither),
and goes to whoever has the keys (`typist`) down the road a
key travels. The taker says what it is typed as and whether it
takes it. A pane's shell (`PaneShell::paste`) writes files as
their paths (`flux-keys`' `paths_as_typed`) and text as it is,
each through `paste_bytes`, in marks where its program asks,
with the view put at rest first as for any typing. It asks its
shell what the program wants at that moment, a take, as a turn
of the wheel does, and not the modes of the last take: a paste
that lands just after vim asked for marks would else go in as
keys typed, and one just after vim left would be marked for a
shell that asked for none. A key goes by the last take, as
before. The sidebar's search field takes text at its caret,
one line, and takes no files (`keys.rs`, `in_the_sidebar`).
What came of it comes back up as one value, `Typed`'s
`outcome` (`Outcome`, in `typing.rs`): `Nothing`, `Taken`,
`Refused` (the shell took none of it, from
`EngineShell::send`'s answer), `FilesNotTaken`, or
`NamesLeftOut`; the worst of what happened, so files a shell
refused are `Refused` though a name was left out too.
`router/paste.rs` matches on it with every kind named. A paste
is one send, whole or not at all: one refused is a warning
notice, "the program is not reading: the paste was not sent",
through `refusal::refuse`. Files handed to what takes none are
said in a warning notice, "files cannot be pasted here", words
that name no taker, as whoever says them asked nobody who took
it. A file whose name cannot be typed is left out and said,
"that file's name cannot be typed", the old Flux's words, and
the rest are pasted. A picture and no
text sends nothing and says so in the old Flux's words, a
notice that is information. Nothing on the clipboard is nothing
done. A clipboard that cannot be read is a warning notice in
the error's own words, cause by cause, through
`refusal::refuse`. A key refused is still the session's
line in the log alone. Nothing pasted is in the log at any
level, nor how much there was: what a file's name was is left
out of the line that says it was not pasted. The chord and the
menu's line are one press run once, by `MenuLink`. (Claude's,
not yet read by Matt: that files travel as files and the taker
writes them; the one `Outcome` and its order; that the search
field takes no files, in words of Claude's, where the old Flux
refused them to its find bar; that a name left out is said and
the rest still pasted, as the old Flux did; that a paste asks
its shell first; and the trait's
use of `flux-clipboard`'s own two types.) Every way out
(the Quit action, the window's close button, the last pane
closing, by hand or as its shell ends) goes through
`way_out::quit`, where Flux will ask first
while a program runs. New, close, next and previous tab are the mux's,
run from here, as split right, split down, close pane and the
four that move the focus are (an arrow goes by the room the views
say the panes are drawn in); a press on a pane gives it the
focus; a
new tab refused (`TabsFull`) or a split refused (`NoSplit`) is
said on screen, a notice in the error's own words, and is a
warning in the log (`refusal::refuse`), as a pane whose shell
could not be started is; what failed on another
thread is said on screen the same way and not in the log again
(`Router::hear`, to `router/news.rs`, which calls the
half of `refuse` that only shows, `refusal::show`).
Flux always has a tab with
a pane; closing the last pane of the last tab quits, and so
does its shell ending. It names
neither winit nor wgpu. The library makes public `run` and what
a test drives with stand-ins: `Router`, what it is made from
(`StateStart`), `WindowShape` and `Handed`, `Engine`
and its `Parts`, a shell's two traits with `ShellStart`,
`Sent`, `NoShell` and `TestCards`, the clipboard's trait
(`EngineClipboard`), the real maker (`ShellSessions`, with
`ShellToStart` and `MarkedShells`), `Saved`, the `Inbox` with its `Messenger`,
`Wake`, `News` and `NotSaved`, the four traits (`EngineWindow`,
`EngineRenderer`, `Clock`, `Settings`) and `SAME_PRESS`. `State`
is not public, and nothing outside the router names it.
`Router` gives two of the state's
parts to read and not to change: its tabs (`Router::tabs`,
the `Mux`) and its sidebar (`Router::sidebar`). The views
are handed
both already, as `Context.tabs` and `Root.sidebar`; only tests
read them from the router today. Its public tests are
`tests/flux_engine_tests/`, a file for each subject, with the
stand-ins and, in `drive.rs`, what the tests share to drive a
`Router`; the made-up `Measure`, the default theme and the
key builders are `flux-testscene`'s. `router.rs` and the
files under `router/` have no tests at their feet: every
test of `Router` is public. Those left at the foot of
`settings.rs`, `menu_link.rs`, `inbox.rs`, `contents.rs`,
`kept.rs`, `wheel_arrows.rs`, `scrolling.rs`,
`reason.rs`, `shell_sessions.rs`, `marked_shells.rs`,
`shell_choice.rs`, `keyboard.rs`, `run.rs` and
`engine.rs` are
of what is not public (of `keyboard.rs`: the keyboard made of
each platform and each choice of the settings; of `run.rs`: the
window's config made of the settings, and that a zsh is handed
the environment's `ZDOTDIR`; of `Contents`: a pane asked for or typed
to that nothing fills, a pane of a tab behind, and where the
person was, that a shell is started with the colors of the
theme its keep was handed and the contents' count of lines;
of `kept.rs`: what a round of closing came to,
each line it logs among them; of `wheel_arrows.rs`: the part
of a row carried, that it is forgotten when told, and the most
arrows a turn is sent as; of `scrolling.rs`: a cell of no
height, which no measurer of a public test has, and a turn of
no rows;
of `engine.rs`: a pane's wake; of the real maker:
the `Launch` it makes of a pane, the fall back to the home
folder, and that a shell and its terminal are started with one
nonce; of a shell's marks: each failure and what is said of it,
and the files put back; of the shell's choice: what it says in the log); three of
`settings.rs`'s run the real thread that writes
the settings file, and wait for it on a channel. What a shell
is told of a cell's pixels is `pixels.rs`: a shell is started
with and told the stand-in's pixels as they were said, at cells
no arithmetic on points gives (one too large for a PTY among
them, which is the session's to judge); a new scale that leaves
the cells tells each shell on screen once, and a pane behind
when its tab comes in front; the same size again tells nothing;
through the `Engine` and its stand-in renderer the pixels of
each scale arrive; and a terminal told new pixels and the same
cells gives no frame, which is no error and changes nothing
drawn, as with a pane that shows why it has no shell. A pane's
cursor is `cursor.rs`, through a real terminal behind
`EngineShell`: text typed and echoed moves the cursor drawn, a
move alone is news that draws, a hidden cursor draws none, the
shape a program asks for is drawn and the settings' again once
it takes it back, the pane in focus is solid and another a
border, the search field's keys and the window losing the
keyboard make every cursor a border, and through the `Engine`
the window is asked for a frame at each. What a program is
told a color is is `colors.rs`, through a real terminal behind
`EngineShell`, with a theme of four colors no theme has: a
pane's shell answers with the colors of the theme the state was
handed, as does each pane opened later; a question is answered
by the terminal of the pane that asked and by no other, and
nothing is typed to any shell for it; and a program that writes
in the default color, one of the sixteen, one of the cube and a
gray, and asks what each is, is told the color its cell is
drawn in. What
becomes of a pane whose shell ends is `shell_ends.rs`: which
pane closes, where the focus goes (a split whose shell ended at
once among them, where it goes on and not back), a tab's only
pane and a tab behind, the last pane of all, an end found at
each of the four takes and said once though its shell says it
twice, and one found by the keep after a closing. A paste is
`paste.rs`, with the stand-in clipboard: the text sent, a
return for each line end, to the pane in focus and no other,
in marks where that pane's program asks, by what it asks at
the moment with news of it still on its way, and with no
escape and no Ctrl+C left in it, files as their
paths, a name that cannot be typed, a picture, nothing, a
clipboard that cannot be read, the search field, files not
taken there, a paste the shell did not take said on screen and
a key not, files refused said as refused though a name was
left out, the view put at rest, the chord and the menu's line each
pasting once and one press as both pasting once, and that no
line of the log at any level holds a marker that was pasted
each of those ways, or its length. The reports of the keyboard
are `focus_reports.rs`, through real terminals: told when
asked and not when not, once for the same thing told twice,
between two panes, with the window without the keyboard, the
search field, a tab going behind, a pane closed, that a
report rests no view, that a report goes by what the program
asks at the moment, and that a shell found ended by the take
before a report has its pane closed in that change. Ten
tests start
a real shell (`tests/pty.rs`, skipped where no PTY opens, as the
session's are): a `Router` made with the real maker, whose
program is a script that sets a made-up home and a fixed prompt
and becomes `/bin/sh`, is handed each pane's news as it comes,
up to a deadline, until the pane draws the prompt; and in the
second a command is then typed as key inputs, and the pane
draws the line the shell echoed, what the command printed on a
row of its own, and the prompt again; and in the third the
shell's program asks the system its screen's size
(`flux-testpty`'s script, typed as key inputs), and reads the
cells of the pane with the pixels the router was handed, and
after a new scale with the same cells, the new pixels; and in
the fourth, of two panes each with a real shell, `exit` typed
as key inputs closes the pane in focus, and the other draws
what is typed next; and in the fifth the state is handed a
theme with a background no theme has, and the shell's program
asks its background (`flux-testpty`'s script, typed as key
inputs) and prints the one it read, once; and in the sixth the
shell prints 200 numbered lines, typed for as key inputs, and
the window is made ten rows taller: the pane draws the ten
lines before those it showed, which had left the screen; and
in the seventh the shell prints 200 numbered lines and the
wheel is turned ten notches up over its pane, which draws the
lines ten before those it showed, and then down past its
rest, where it draws the newest again; and in the eighth the
stand-in clipboard holds a command, which is pasted by its
action and drawn on the shell's command line, and Enter then
runs it and the pane draws what it printed. The last two start a
real zsh, skipped where there is none, with a made-up home whose
`.zshrc` sets the prompt: a command and `exit` are typed as key
inputs, and the pane draws what it did with no marks, while its
terminal logs each mark up to `exit`'s, in order; the second with the script
files removed after they were written, which are there again.
The wheel is `wheel.rs`: with noting shells, that the wheel
scrolls the pane under the pointer and no other and the focus
stays, the rows a notch and a distance come to, that the wheel
over anything but a pane or with the sidebar's edge held
scrolls nothing, that what is typed puts a turned view at rest
and what sends nothing does not, and that a key with no wheel
turned asks its shell nothing; and through a real terminal
behind `EngineShell`, that the wheel turned up draws the lines
that had left the screen and down the newest again, that a
trackpad's part of a row puts the grid that part above its
pane, the oldest line, a key typed that draws the view at
rest, a scrolled view that stays while its program writes, and
on the alternate screen the arrows in both forms, the part
carried, nothing where mouse reports or no arrows were asked,
the main screen's view as it was after, that a swipe sideways
asks a shell nothing, and that a wheel goes by what the
program asks now, each way, with news of it still to come.
`flux-pty`
and `flux-testpty` are `[dev-dependencies]` entries for it: the
first only to tell "no PTY opens here" from any other failure.
The `picture` example (`examples/picture.rs`) draws the app
itself to a PNG with no window, for seeing what Flux looks like
where it cannot be run: it makes a `Router` as the engine
does,
but for its shells, takes
it through a named scene's few steps (`scenes`) by its public
face, and draws its list with the headless renderer. Its
`composing` scene hands in the inputs an input method would send,
as none can be pressed there. It reads no
file of the person's and nothing of their environment: the
default settings, the built-in default theme, the platform's
default keys, a made-up home folder, a clipboard of its own
that holds nothing, and in every pane the test
card's fixed screen. It starts no shell. One scene, `no-shell`,
is handed a maker that starts none: its one pane shows why, and
a split is closed again with a notice. One scene, `vim`, fills its pane with a
terminal fed `flux-screenbuffer`'s recorded vim, up to where vim
is at rest, in a window made as large as puts 80 columns and 24
rows in the pane. vim with no settings of its own colors one
thing, the tildes past the file's end, in bright blue, and the
picture shows them so. One scene, `scrollback`, fills a pane of
80 columns by 12 rows with a terminal fed a prompt, 30 numbered
lines (one red, one longer than the pane is wide) and the
prompt again, and then makes the window tall enough for 30
rows (`Step::Hold`): the lines that had left the screen are
drawn above it, from what the terminal keeps. One scene,
`scrolled`, fills the same pane with the same lines and hands
in a wheel turned five rows and a half up over it: the pane
draws lines that had left the screen, the first of them half
off its top. Two scenes, `mascot` and `mascot-tall`, fill a pane
with a terminal fed Claude Code's mascot on a background of its
own and a run of shades: the first at the default line height,
the second at 3, the one setting of a scene that is not the
default. Two more, `boxes` and `boxes-tall`, are a framed table, a
rounded box and the other strokes at the same two line heights.
One, `wide`, is Chinese, Japanese and Korean words in a framed
table, with the cursor on the second cell of a wide character and
a cut one after it.
