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
or view asks the time and each is tested with made-up moments.
With it goes the calendar's `date`, for the history alone. At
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
person's doing. Four things are told today: a write to the
settings file that was not made (`NotSaved`: the changes, and
the `WriteError` as its cause), a pane's shell with
something new (`News::Shell`: the pane's id alone: what is new is
taken from the shell on the thread that draws), a branch that was
read (`News::Branch`), and commands run before (`News::History`).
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
up, a rail that moves on, and the time of a command that runs. None
changes a tab or the panes' room.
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
name for each thing (`KeepWith` in `keep_with.rs`: `text`, who
measures; `pixels`, who says the cell in pixels; `theme`;
`has_keyboard`, the pane that has the keyboard, if one has; and
`now`), made
in `router/panes.rs` at each keep, so one thing more for a keep
is a field there. A shell is started with a `TerminalSetup` of the
theme's palette (`Theme::palette`) and the count of lines, made where
a
tab has a pane to fill, and not at each keep. So a theme
changed later is one assignment behind the door, and the next
shell has it. Nothing changes a theme while Flux runs: the step
that does adds only the telling of each shell that runs,
through a new method of `EngineShell`, as a size is told.
A `PaneContent` (`pane_content.rs`) is
what fills one pane, with private fields: what it holds
(`Fills`), the size that was last told (a `flux-math`
`TerminalSize`, so the same cells with other pixels or another
part of a row over is another size), whether it was last
told its pane is on screen, and the last frame it gave: what
every pane has. `Fills` (`fills.rs`) is a shell or the reason
there is none, and has a method for each thing that turns on
which (`tell`, `show`, `take`, `type_in`, `scroll`, `ended`), so
`PaneContent` matches on neither and a new thing to ask is one
method there. What only a pane with a shell has is one value,
a `PaneShell` (`pane_shell.rs`): the shell, whether it has
ended, what its program last asked for and what its marks last told
of it (`Latest`'s `modes` and `facts`,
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
So a pane that has content has a frame, there is no second map to keep
in step with the first, and what a pane comes to have besides is a field
of `PaneShell` (a program's title is among its facts); where its view is
scrolled to is its shell's own, in its terminal, and no field here. A `Latest` is
taken apart in one function, `PaneShell::take`, which names every field:
one it gains stops the build there, so nothing a shell gives once is
dropped unseen.
How long a command has run (`run_time.rs`, `RunTime`, the shell's; all
of it is Claude's, not yet read by Matt). A take says which command
runs, by its block, with a frame or with none. The keep that ends the
change in which one was first seen stamps it, as only the engine reads
the clock: so its time is short by the moment its shell's news took,
in a pane behind as in front.
The clock draws it again at each whole second, and only while the pane
is on screen and the command's header is in its frame.
A shell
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
`PaneShell::type_in` hands it to the pane's box while that has the keys
("The box", below), and else matches on the message with every kind named.
A key asks `flux-keys`' `key_bytes` with the keyboard
that came with it and what the program asked
(`read` in `asks.rs`, which names every field of `Modes`, makes of them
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
one send (below, "Paste"). Text still being composed is not shown at
a program's cursor yet, and sends nothing. That a key the method took is
not also a key input is the window's contract (`flux-window`). A
reason takes no key, and says nothing. A shell that has ended is
not held back from: its pane is closed in the change that
learns of the end, so nothing is typed to it after, and what a
session is sent once its writing has ended it drops by itself.
Nothing on this path is in the log,
at any level, not a count. A key sent changes nothing drawn by
itself: the shell's echo comes back as news. One thing typed
does: whatever is sent a program as typed finds its pane's
view at rest, as in the old Flux (`pane_shell/typed.rs`; what sends nothing leaves the
view where it is). So where the wheel has turned the view
since it was last put at rest, the shell is told to rest
before the bytes are sent, and then asked what it has, and
`type_in` gives back the frame, one method a layer as the
answer always went: the pane is drawn at rest in the frame of
the key that did it. Where no wheel has turned it, a key asks
its shell nothing, as before: `PaneShell` keeps that one fact
(`wheel_turned`), which is not whether the view is away from
its rest, as only the shell knows that; a view the wheel
brought back down is told to rest once more, which moves
nothing. (The flag is Claude's, not yet read by Matt.) A pane
typed to
that nothing fills is an error in the log, once a pane, without
what was typed.
The box (`pane_box.rs`, `PaneBox`; the design's, each choice under it
Claude's, not yet read by Matt) holds the views' `InputBox`, what passes
between that and the shell (`handover.rs`, `Handover`), and who has the
keys. `PaneBox::has_keys` is the one answer to that: a key, a paste, an
input method, the caret drawn and its place for the system all go by it.
- Enter hands the shell all its lines as one. The caret goes and the keys are
  the program's at once; the text stays until the shell has it, and is then in
  the column. After 150 ms without the keys the box is dim.
- The shell is told the box's height in the change that gave it other rows.
- A line cut on its way or refused is there to edit, with no word on screen.
- With no word of it the text stays, dim, and the keys are the program's,
  Ctrl+C and a second Enter too. The ask at the next prompt settles whether it
  ran, or one at a later: that is never guessed, and no other line is sent.
- A prompt open for 50 ms is asked what lies on its line, which goes in front
  of the box's text. Sooner, a command typed ahead would have the ask in its
  output. Typing waits for none of it. An Enter before that takes the ask
  along. What is sent past the box has the prompt asked again.
- Ctrl+C, Ctrl+D on an empty box and Ctrl+L are sent the shell. A key it has
  no use for does nothing: Ctrl+R and Shift+Tab too, until later steps.
- Tab completes the word at the caret ("Tab", below).
- Typing in the box leaves a scrolled view where it is; what is sent rests it.
Beside the line (`beside.rs`; the old Flux's rules, how they are held Claude's,
not yet read by Matt), looked at after each change for the pane that has the
keyboard:
- Its colors (`coloring.rs`), by `flux-words`' tokens, the names its shell has
  said and what the disk says. Red is for a plain name alone that nothing the
  shell knows begins with while it is typed, and that is nothing in its folder.
  What the disk has not said yet is asked of a worker (`paths.rs`, `EnginePaths`)
  and is plain until the answer comes, as news; typing never waits. Each path is
  asked for once, until the line is empty again.
- The rest of the newest command that begins with all of it, while the caret is
  at its end, with no walk, no selection and no menu. Right or End takes it, and
  Alt+Right a word: only ever what was drawn.
Selecting (`router/selecting.rs`; the old Flux's rules, and what follows is
Claude's, not yet read by Matt). A press in a pane begins a selection in its
output or its box, one of the two at a time; two within half a second take a
word, three a line, and one with Shift goes on from where it was. A drag past
the output's edge scrolls by the clock. What is selected is the terminal's or
the box's to keep. An edit of the line, an Enter, or an Escape the box has no
use for lets go of the output's; while a program has the keys Escape is its.
Copy and cut (`router/editing.rs`) write the clipboard on the thread that
draws, as a paste reads it. A move to another pane with one pane alone, and an
undo while a program has the keys, are no actions: their keys are typed. A
program that asks for the mouse is not told of a press yet.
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
(`resize`, a `TerminalSize`: its cells, one cell's pixels and its
pane's heights, in one telling), told whether its pane is on screen (`show`:
shown from its making, and one not shown wakes the engine for its end
and its facts, and need not for its screen), asked what it has
(`latest`, one call that gives one value, `flux-paneframe`'s `Latest`,
whose frame is none where nothing is new), sent bytes for its
program (`send`: queued, and it never waits; it says what
became of them, the engine's own `Sent`, `Taken` or `Refused`,
made of the session's in `shell_sessions.rs`), told to move its
pane's view some rows through what its program wrote
(`scroll`, a `RowsUp`) and told to put the view back at rest
(`rest`), and told the branch of a prompt (`branch_is`): the take after
any gives the frame, where that changed what is shown. What is read of a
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
(`MainArea::pane_sizes`), with the cell's pixels. The views'
rule gives cells and heights, and `keep` joins the pixels on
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
A pane is in the folder its shell last said (`folders_follow`, the
last thing `keep` in `router/panes.rs` does, so whichever take found
it; Claude's, not yet read by Matt). The mux's pane is told, and
a tab's row, a new tab and a split read it there as before. It is only
news to the mux: no shell is told anything, and no keep follows. One
not named from the root is not taken, and is an error in the log, as
`flux-marks` reads none; a shell that says none, or stops saying,
leaves its pane where it was. The disk is not asked whether the folder
is there: a worker's answer would be old by the time a shell starts,
so the start looks all the same, and falls back (`ShellSessions`,
below).
What a tab's row says (`PaneShell::says`, a `flux-views` `RowSays`; what
of it is not the old Flux's is Claude's, not yet read by Matt). The
words are those of the tab's pane in focus and the dot the strongest of
all its panes (`contents/frames.rs`). The branch is the newest prompt's,
and is left out while the shell is in another folder than that prompt
was drawn in. What ended while its tab was not in front is kept by the
pane's shell (`Watched`): a code that is not 0 failed, any other end or
one that was missed finished, and the worst stands until the tab comes
to the front, or the pane closes. What ends in front, in a pane beside
too, is seen.
A pane notes where a take, or being shown, changed what it says, and the
end of `keep` in `router/panes.rs` asks each once (`rows_changed`): so a
frame is asked for whichever take found it, in a tab behind too, and
none for output there. A program that sets another title many times a
second costs nothing more in front, where it is one more thing written.
Behind, each take finds one, the last, and asks for a frame of the
window: wakes are merged until the take, and nothing slows them further.
Branches (all of it is Claude's, not yet read by Matt). As a take shows
a prompt for the first time, in a tab behind too, the end of `keep` in
`router/panes.rs` asks for the branch of the folder it was drawn in,
once a prompt and a folder. Who looks it up is met at a trait (`branches.rs`,
`EngineBranches`): it is asked, never waits, and answers as news, which
goes to that prompt's block and no other; for a pane or a block that has
gone, or a block drawn again in another folder, it is nothing. Flux's is `BranchWorker`, one thread that calls
`flux-git`, with at most one question waiting for each pane, the newest
(`flux-lookup`'s `Questions`).
A folder that never answers holds that thread up for good, and nothing
else: it is not joined. A file that cannot be read is a warning
once a fault, naming no folder. The branch is read a moment after the
prompt is drawn, so a command that changes it within that moment has the
new one; a change made from elsewhere shows at the next prompt.
Tab (all of it is Claude's, not yet read by Matt). Where one thing fits the
word at the caret it is filled in, and where several do, as far as they agree;
where they agree on no more, a menu of them opens. `Completing`
(`completing.rs`), one for each `PaneBox`, is idle, waiting or offering. A slash that needs no look is put in at once. Else,
at the end of the `keep` that follows, a folder or a repository's branches are
asked of `EngineCompletions` (`completion.rs`; Flux's is a `flux-lookup`
`LookupWorker`), and the answer is news, with the question.
- It is used only by the last Tab, and only where the text, the caret and what
  the word is looked up by are as they were: the shell is asked first what it
  has, as a `cd` typed ahead may have it elsewhere. That Tab waits no more once
  anything is typed, pasted or composed, the caret moves, a command ran, or the
  pane loses the keyboard, though all be put back.
- Each Tab looks anew, so a file made since is seen. One pressed again at the
  same line is the same question, asked again.
- Typing waits for none of it, and nothing on screen says that a disk is slow.
  Up to four threads look folders and branches up, and each that comes on a
  disk that never answers is held for good: with four, no Tab is answered until
  a restart. The branch in a header has a thread of its own, and that is one.
- With no folder said, only whole paths and `~` are looked for.
- What cannot be read is a warning once a fault, naming no folder, apart from
  what a header's branch says of the same.
The menu is `flux-views`' `Menu`, of rows `Completing` makes (`Offer`).
- `PaneBox::key` hands it each key first, and nothing else does: what is no key
  of a menu's is the box's as ever. Typing narrows what was found, with no look,
  and the row chosen stays so while it fits. All that would drop a Tab that
  waits closes it, as does another folder; and a press on anything but it.
- A key that is held goes on only where that is safe: Up, Down and Tab go on
  through an open menu. At the box a held Enter runs nothing, and a held Tab or
  Escape does nothing, as each was pressed for something else. Once a program
  has the keys it is told of each, as in any terminal.
- The end of each `keep` fits it to its room (`fit_the_menu`): with room for no
  row it closes, as it would take keys unseen. So only the pane that has the
  keyboard has one, and `Hit::Menu` needs not say whose.
- A key typed at a menu of 10,000 goes through them all (0.5 ms, timed once, in a
  release build), in the order the lookup's thread put them; a draw asks for the rows in
  view alone. A list that was cut does not say so.
The history (`history.rs`; what of it is not the design's is Claude's, not
yet read by Matt). There is one for all panes, `State`'s `SharedHistory`: the
`flux-history` `History`, lent to a pane's box with each key
(`Typing::Key`), and who has it on the disk, met at a trait
(`EngineHistory`), Flux's being `flux-lookup`'s `HistoryWorker`.
- Each command a shell says it started goes in as it ran, in a tab behind
  too, with the moment its take was. A pane notes them, and each `keep_once`
  asks for them (`for_history`) before the next drops a pane that ended: so
  an `exit` is kept. One started in a pane closed by hand before any take of
  it is not, nor one whose line the shell could not say.
- For Matt to rule on: Flux writes down a command that its zsh is told not to
  keep (`HISTORY_IGNORE`, a `zshaddhistory` hook, no `HISTFILE`), as the old
  Flux did. Only one that starts with a blank is left out.
- The shell's file is asked for again as a walk begins, and as the window gains
  the keyboard. A walk waits for nothing: what comes in it is below the
  person's place, and Up has it from the next walk on.
- Files read late go before what ran since, and move nobody. Which is the
  shell's is worked out at start (`shells_history`). None of it is logged.
The list of it (`recalling.rs`; the old Flux's panel, but where it says so) is
there while a box walks, by Up, or is searched, by Ctrl+R, and no longer: the
box's own walk says so, whatever ended it.
- Enter puts the command in the box and the next Enter runs it, as the order
  for this step said; the old Flux ran it at the first. Escape gives back what
  was being typed, and so does an undo.
- A search looks for every word, in any order and any case, and has the keys
  that type, Backspace, Up, Down and Ctrl+R. Any other key, or a paste, ends it
  and acts on the command found. What an input method is still making is not
  shown there.
- With no room for a row a walk goes on without it, and Enter then runs the
  command. A press on anything else leaves the command in the box, and a Tab
  too, whose menu takes the list's place. A turn of the wheel moves the command
  chosen once it would be out of view. (These are Claude's, not yet read by
  Matt.)
- Its commands are copied as it opens, and as the history has others at a key:
  10,000 at most. A search goes through them all at each key, on the thread
  that draws; how long that takes is not measured.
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
`keep_with.rs` and no other file, and `cell_pixels` by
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
ends found each way, at news and by another take. Shells go to other
folders the same two ways, and each pane is where its shell last said;
and they start and end commands, and each row says what they last said.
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
A shell whose folder is gone, or may not be entered (the session's
`NoFolder`), starts in the home folder, the old Flux's rule for the
first; and with no home folder to start in, where Flux itself is
(Claude's, not yet read by Matt). So a folder never refuses a tab or a
split. Each is a warning in the log that names no folder, as it is one
a shell said; the old Flux also said so in a notice, which is not
ported. The pane is called by its folder until its shell says where it
is. Any other failure is a `NoShell`. The look at the folder is on the
thread that draws, and so is the fork: a dead network folder can hold
both up (an exception to the rule on what waits, Claude's, not yet read
by Matt).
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
`shell_news.rs`, `shell_ends.rs`, `typing.rs`, `cursor.rs`, `colors.rs`,
`wheel.rs`, `paste.rs` and `focus_reports.rs` use it) and in the
`picture` example.
The engine names `flux-terminal` for the one value, the `TerminalSetup`,
and for nothing else outside its tests and the example.
A pointer move redraws only when the hit under it that shows the pointer
has changed, which is when a mark or a tooltip comes or goes. A drag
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
sidebar's search field while it has them, and else to the pane in
focus: its box, or its shell. A press on the field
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
takes it. A pane's shell (its `paste`) writes files as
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
`Refused` (the shell took none of it), `TooLong` (the box has no
room for all of it, and a notice says so), `FilesNotTaken`, or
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
`kept.rs`, `watched.rs`, `wheel_arrows.rs`, `scrolling.rs`, `branch_worker.rs`,
`reason.rs`, `shell_sessions.rs`, `marked_shells.rs`,
`shell_choice.rs`, `keyboard.rs`, `run.rs` and
`engine.rs` are
of what is not public (of `keyboard.rs`: the keyboard made of
each platform and each choice of the settings; of `run.rs`: the
window's config made of the settings, and what of the environment
names a zsh's files; of `engine.rs`: what wakes the loop; of the real maker:
the `Launch` it makes of a pane, the fall back to the home
folder, and that a shell and its terminal are started with one
nonce; of a shell's marks: each failure and what is said of it,
and the files put back; of the shell's choice: what it says in the log); three of
`settings.rs`'s run the real thread that writes
the settings file, and wait for it on a channel. What a shell
is told of a cell's pixels is `pixels.rs`; a pane's cursor is
`cursor.rs`, and what a program is told a color is is `colors.rs`, each
through a real terminal behind `EngineShell`. What
becomes of a pane whose shell ends is `shell_ends.rs`, a paste
`paste.rs`, with the stand-in clipboard, and the history
`history.rs`, with a stand-in for the disk. The reports of the keyboard
are `focus_reports.rs`, through real terminals. Those that start a real
shell are `tests/pty.rs`, skipped where no PTY opens: a `Router` made with
the real maker, whose program is a script that sets a made-up home and
becomes `/bin/sh` or a real zsh.
The wheel is `wheel.rs`, a header's time `headers.rs`, its branch
`branches.rs`, Tab `completion.rs`, its menu `menu_of_names.rs`, the history's
list `recalling.rs`, the colors and the gray `box_beside.rs`, the folder a pane is in `folders.rs`, and a tab's row
`tab_rows.rs`.
`flux-pty`
and `flux-testpty` are `[dev-dependencies]` entries for it: the
first only to tell "no PTY opens here" from any other failure.
The `picture` example (`examples/picture/`) draws the app
itself to a PNG with no window, for seeing what Flux looks like
where it cannot be run: it takes a `Router`
through a named scene's few steps (`scenes`) by its public
face, and draws its list with the headless renderer. Its
`composing` scene hands in the inputs an input method would send,
as none can be pressed there. It reads no
file of the person's and nothing of their environment: the
default settings, the built-in default theme, the platform's
default keys, a made-up home folder, nothing copied or run before, and in
every pane the test card's fixed screen. It starts no shell. One scene, `no-shell`,
is handed a maker that starts none. `vim` is `flux-screenbuffer`'s
recorded vim at rest, in a pane of its 80 columns and 24 rows.
`scrollback` is lines that had left the screen, drawn above it once the
window is taller (`Step::Hold`), and `scrolled` the wheel turned five rows
and a half up over them. `mascot` and `boxes` are block elements and
the borders programs draw, and `wide` words of two cells a
character. `header`, `header-running`, `-scrolled` and `-panes`, and `box`,
`box-empty`, `-running`, `-lines`, `-wrapped`, `-most`, `-panes`, `-colors`,
`-offer`, `-history` and `-search`, are made-up
sessions of a shell with marks (`headers.rs`), and `menu`, `menu-branches` and
`menu-panes` the menu a Tab opens there (`menus.rs`). A name with `-tall`
after it is the same at a line height of 3. Three, `rows`, `rows-rail` and `rows-opening`, are six tabs with
such sessions, some of which go on once their tab is behind.
