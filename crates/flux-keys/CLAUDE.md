# flux-keys

What Flux can do and which keys do it, ported from the
old Flux's. Every `Action` is one row of the table in
`constants.rs`, with its name in the settings file, its label and
its group (`Category`); the enum and its list come from that table.
A `Chord` is modifiers and a key, read from text like
`"cmd+shift+b"` and shown as `Cmd+Shift+B`, or `⇧⌘B` where room is
tight. The
`Keymap` turns a key press into an action, with the defaults of
each platform (Cmd on a Mac, Ctrl+Shift on Linux), rebound by the
settings file's `[keys]` (`with_overrides`). A line there naming
one of the old Flux's actions that Flux has not yet
(`LATER_ACTIONS`) is no mistake: it waits for the action. A
key is asked of the keymap once (`key_is`), and the answer is
one of three (`KeyIs`): the press of a chord, which runs its
action; the rest of a chord, held down or let go, which is
nobody's; or typing. So whoever types what is no action's
cannot type a held chord's repeats, and need not remember to
ask. The answer goes by the modifiers held at that moment: a
chord's key still held after its modifiers are let go repeats
as typing. The views
use `Action` for buttons, and the window for the menu bar. An
action is something worth a key, a menu line or a palette line: a
setting's control, or a press on one tab's row, is not one.
`menu.rs` says which action is in which menu (`MENUS` in
`constants/menus.rs`, the old Flux's plan less the lines whose actions
Flux has not yet; Edit is back with Paste, its one line, third
as the old Flux had it, and Help comes back with its first
action): plain data, the same on every system, with the lines the
system provides itself (`SystemItem`: About, Hide, Minimize).
Every action is in one menu and no more, and a test keeps a new
one from being left out. Quit is Flux's own action, never the
system's line, which would end Flux without asking.
`key_bytes` (`key_bytes.rs`, the old Flux's, ported with its
tests) says what a key sends the program in a terminal: a
`flux-input` `KeyInput`, the modifiers held, what the person's
side says of the keyboard (`Keyboard`, `keyboard.rs`) and what
the program asked of it (`Asked`) in, the bytes
out, or none. It is pure: it knows no window, PTY or screen,
and reads no platform. The keyboard is handed in, so every
keyboard's bytes are tested on any machine. A `Keyboard` is a
Mac's, with which of its Option keys are Alt (`OptionAsAlt`:
`Neither`, `Left`, `Right` or `Both`), or Linux's, where Alt is
Alt and there is nothing to choose: an enum, so no keyboard
holds a choice that means nothing. `OptionAsAlt` is here, beside
the encoder it is a fact for, and the window is handed the same
type, as it is handed the `Keymap`. There are two ways
of saying a key. The old one (xterm's) sends a key that types as
its text, and a key that does not as an escape sequence with the
modifiers as a number in it (`CSI 1 ; 5 C` is Ctrl+Right); the
arrows, Home and End are `ESC O A` and not `ESC [ A` while the
program asked for that (`Asked`'s `app_cursor`, DECCKM). The
newer one, the Kitty keyboard protocol
(`CSI code ; modifiers u`), is spoken as far as the old Flux
spoke it (`tell_apart`, `all_keys`, `with_text`; no key
releases, no alternate layouts), and nothing sets those three
yet (`flux-screenbuffer`, below). Three rules are its own. A key
with Cmd held sends nothing: Cmd is Flux's own. (The old Flux
let Cmd+Backspace through as Backspace; that is not ported.) A
key let go sends nothing, and a key held down sends again.
Whether Alt held with a key that types is Alt turns on the
keyboard (`alt_is_alt`; the rule and its four cases are
Claude's, not yet read by Matt). On Linux's it always is, and
on a Mac's with both Option keys as Alt. On a Mac's with
neither it never is: Option types characters, and what it typed
is sent as itself (Option+B is `∫`). With one Option as Alt the
encoder is told that an Option is held and not which. The
window has the system leave out what the Option that is Alt
would have typed, so Alt is Alt when the text is the key's own
character, in either case whatever Shift is, and otherwise the
text is sent as it is. (Either case, as Caps Lock gives a
capital with no Shift held, and the Option that types gives a
key's own letter in neither: Option+B is `∫`, with Shift `ı`.
So Caps Lock with Alt+B is `ESC B` here as on Linux.) Two
limits of that. On a layout where the other Option
types a key's own character, that one is Alt for it too. And
with Control held the system leaves nothing out and neither
Option types a character, so with Control and a control
character as the text either Option is Alt.
Where Alt is Alt, the old way sends an escape and then the
text (Alt+B is `ESC b`, Ctrl+Alt+C is `ESC` and the control
character); the newer way has it in the modifiers' number, a
key told apart is sent the new way for Alt as for Ctrl, and no
text goes along with a chord. Where it is not, it is left out
of the number. Option
alone with Left or Right on a Mac's keyboard sends the shell's
own "back a word" and "forward a word" (`ESC b`, `ESC f`),
whichever Option keys are Alt: Terminal.app, Ghostty and
WezTerm keep the two so, and `ESC b` is what Alt+B sends. A
key that does not type says Alt on every keyboard, as before
(Alt+Enter is `ESC` and Enter). A
named key with
no form of its own (F13, a media key) sends whatever text the
system gives with it, as in the old Flux. Each key's bytes are
rows of tables in `constants.rs` (`CONTROL_KEYS`, `OLD_FORMS`),
searched from the first row.
`Paste` is a row of the action table, in the group `Edit`, with
the old Flux's name, label and key: the leader and V (Cmd+V on a
Mac, Ctrl+Shift+V on Linux). What a paste sends is said beside
`key_bytes`, pure, in `paste.rs` (its marks and signs in
`constants.rs`). `paste_bytes` is
handed the text and whether the program asked for marks round a
paste (mode 2004). Where it did, the text goes between
`ESC [ 200 ~` and `ESC [ 201 ~`, its line ends as they were
copied, with three characters first taken out of it, in one
pass (`NOT_IN_A_MARKED_PASTE`): every escape (U+001B), the one
character that means `ESC [` (U+009B), and every Ctrl+C
(U+0003). With no escape left there is no end mark in the text,
whole or in halves, and nothing for the closing mark to join
with: left in, an end mark would end the paste early and the
rest would reach the program as typed. Ctrl+C goes as some
shells end a marked paste when one comes. Marked text with
nothing left in it sends nothing. Where the program asked for
no marks, each line's end, a line feed alone or after a return,
is sent as one return, the key that ends a line: a program that
reads keys raw takes a line feed as Ctrl+J, and for one that
reads lines the PTY turns the return into a line feed. Nothing
else is changed there, an escape neither. No text sends
nothing. Both rules are Alacritty's (its `event.rs`, `paste`),
with U+009B added, and both differ from the old Flux's, which
took out the end mark alone, reading all the text again for
each layer of marks nested in it, and sent a line feed as it
was (its `Pane::paste`). (Both are Claude's, not yet read by
Matt.) `paths_as_typed`
writes copied files as the old Flux typed them to a program:
each path with a backslash before every character that is not
plain (a letter, a digit, a letter past ASCII, or one of
`_ - . / , : @ % +`), and a space after each. A path that is
not text, holds a control character or has no characters at
all is left out and counted
(`TypedPaths`' `left_out`); a `TypedPaths` prints only that
count. How a path is quoted is no matter of keys: it sits here
as a stand-in until the input box, which will quote a path by
the quote open at its cursor, or dropped files need it, when it
gets a crate of its own, which is Matt's to decide (Claude's,
not yet read by Matt). `keyboard_report_bytes`
(`keyboard_report.rs`) says what a program that asked to be told
of the keyboard (mode 1004, "focus reporting") is sent: `ESC [ I`
for `KeyboardReport::Gained` and `ESC [ O` for
`KeyboardReport::Lost`. It is named for the keyboard, as the
window's own gain and loss are, and is no focus of the mux's.
Its public tests are `tests/flux_keys_tests/`, a file for each
subject (`paste.rs` is a paste's bytes and files' paths,
`keyboard_report.rs` the two reports; `alt.rs` is the table of
what Alt sends, a row a key,
on Linux's keyboard and a Mac's with each choice). The few left at the foot of `keymap.rs`, `chord.rs` and
`key_bytes.rs` name what is not public: each platform's leading
modifiers, `LATER_ACTIONS`, the table of named keys, a keymap's
bindings, a chord's label or signs for a platform asked for, and
that no key has two rows in the tables of what a key sends.
