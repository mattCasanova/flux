# flux-clipboard

The system's clipboard, to read and to put text on (Matt's yes to
the crate and its library, 2026-12-22). The only crate that
names `arboard` (version 3, with its default features, as the
old Flux had it: the one feature is what reads a picture), and
none of its types is in the public API; it names none of Flux's
crates. A `Clipboard` is made without asking the system for
anything: the system's clipboard is opened at the first `read`,
so one that cannot be opened is that read's error and no
failure at start, and is tried again at the next. `read` gives
what the clipboard holds as one value, `Held`, in the old
Flux's order (its `handle_paste` and `Board`): `Files`, their
paths, where any were copied; else `Text`, where there is any;
else `Picture`, a picture and no text; else `Nothing`. Each
kind is asked for only where the one before it gave nothing, a
picture last, as the system reads one whole to say it is
there; a picture that is there and could not be decoded is a
`Picture` all the same, and a warning. A kind the clipboard
has none of is no error; any other failure of a read ends it
(`ClipboardError`: `NotOpened`, or `NotRead` with which `Kind`,
each keeping its cause). A file's path is handed on as the
library gave it: the old Flux took a return off the end of
each, which `arboard` 3.7.0 takes off itself as it splits the
list of copied files (`paths_from_uri_list`), so a second one
taken off would be a name's own. On X11 a read that timed out,
after the library's 4 seconds, comes back as "nothing there"
and cannot be told from it: a clipboard whose owner hangs reads
as an empty one. The rule is a private function over a private
trait of the three reads (`board.rs`), so it is tested with a
made-up board: no test and no example reads the real
clipboard. `Held` prints its kind and never what it holds
(`Files(hidden)`), as what was copied is no line of the log's.
`write` puts text on it in place of all there is, and says nothing
of it in the log. A read
waits on the program that owns what was copied, and where it
is made from is its caller's to answer for (`flux-engine`,
below, "Paste"). Its public tests are
`tests/flux_clipboard_tests.rs`: what is printed, the errors'
words and causes, that a clipboard is made without the system,
and that only this crate names the library and no public item
is written with its types.
Those of the rule are at the foot of `board.rs`. (That the
clipboard is opened at the first read and not at start is
Claude's, not yet read by Matt.)
