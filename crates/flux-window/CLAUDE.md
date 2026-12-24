# flux-window

The operating system's side, the window and its event
loop. winit lives here and nowhere else, and no winit type is in its
public API. It opens the window (winit makes one only inside its
running loop), hands it to the engine, and keeps only the engine,
which it calls through the `App` trait. Each time the loop is
about to sleep it asks the app when to wake it (`before_sleep`,
the old Flux's way) and sleeps until then, or until the system
sends an event; with nothing on a clock it sleeps until an event.
Another thread wakes the loop through a `Waker` (`waker.rs`),
which `run` hands the app's `start` beside the window: it is
`Clone`, `Send` and `Sync`, and has one method, `wake`. Wakes
are merged: however many are sent before the loop takes one, the
loop is woken once and calls `App::woken` once, which says only
that there is something to look at. The loop notes that none is
waiting before it calls the app, not after, so a wake sent while
the app is at work wakes it again; a wake that comes with no
app to hand it to is taken all the same. A wake sent after the
loop has closed is said once, at debug. What is sent to the loop is
one private type (`Sent` in `shell.rs`): a pick, or a wake.
It ends the loop only when
the app says it is `quitting`: the close button is an input,
`QuitRequested`, that the app may answer by asking first. The GPU reaches the window
only through `Window`'s raw handles (`raw-window-handle`). Keys,
mouse, focus and scale reach the engine as `flux-input`'s `Input`
through `App::input`; `os_input.rs` is the one file that reads
winit's events to make them, with the mouse in points.
The window allows input methods from when it is made (`window.rs`;
winit keeps them off until asked, and the old Flux never asked),
so a Mac's dead keys join their letters and Chinese, Japanese and
Korean can be typed. `os_input.rs` makes `Composing` of winit's
preedit and `Composed` of its commit; an input method turned off
ends composing, and one turned on is no input. What winit 0.30.13
then sends on a Mac is known from its source
(`platform_impl/macos/view.rs`), as nobody can press a key in a
test: a plain letter is still a key; a dead key is text being
composed and then text composed, with neither key's press; a key
the method does not want (a chord, or Enter with nothing being
composed) is still a key; and a modifier's own press is a key at
any time. winit sends an empty preedit before each commit. On
X11 it sends no key at all while text is composed.
The window is told which of a Mac's Option keys are Alt when it
is made (`WindowConfig`'s `option_as_alt`, a `flux-keys`
`OptionAsAlt`; `option_keys.rs` makes winit's value of it, and
does nothing off a Mac). That too is known from winit's source
(`replace_event` in the same file) and not from a key pressed:
for an Option that is Alt, winit hands on the key with the
characters it types without Option, Shift still counted, so no
special character comes and no accent waits for its letter; Alt
is still said held; the other Option types as before; and with
Control or Cmd held winit changes nothing for either.
winit's own `Debug` of an event prints what a key typed and what
an input method sent, so no log line uses it: `os_input::kind`
names an event's kind in fixed text, and that is all `shell.rs`
says of one that comes with no window open.
`Window` gives its size in points (`size`) and in pixels
(`pixel_size`, for the renderer), and its `scale`. On a Mac what
Flux draws reaches the window's top, under a title bar that shows
only its red, yellow and green buttons (`shell.rs`, the old Flux's
window options); `buttons_width` says how far from the left they
reach, in points, and is nothing elsewhere. `set_pointer` shows a
`PointerShape` as the system's cursor. `set_caret_area` tells the
system where the text being typed is, a rect in points, so an
input method's list of candidates opens beside it and not over
it (on X11 only the rect's corner is used). On a Mac it builds the
menu bar (`menu/mac.rs`) from `flux-keys`' plan, with the app's
name, its version and the `Keymap` that `main` hands it
(`MenuConfig`): a line shows the key the keymap gives its action,
if that key has Cmd in it, so a menu never takes a key that
would be typed. A key muda cannot show (the plus key) is a
warning in the log, and the line has none. A line picked is sent
to the loop, which wakes and hands the app its action
(`App::pick`). Elsewhere there is no menu bar (`menu/none.rs`):
on Linux muda would pull in GTK. The only crate that names muda.
muda keeps one handler for a pick in the whole process, as `log`
keeps one logger; `menu/mac.rs` is the only place that sets it.
With no menu bar (one that could not be built is an error in the
log) Flux still runs.
Its public face is the window and its loop, which a test cannot
open, so its public tests are three, of `RunError`
(`tests/flux_window_tests.rs`). The rest stay at the foot of
their files, of what is not public: what `os_input.rs` makes of
winit's events and of a caret's area, the menu's keys and its error (`menu/mac.rs`),
winit's value for each choice of the Option keys
(`option_keys.rs`, on a Mac only, where winit has the type),
how long the loop sleeps (`shell.rs`), and how wakes are merged
(`waker.rs`, with a counter where winit's proxy would be, which
only a running loop gives).
