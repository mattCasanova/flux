# flux-shellsession

One running shell, a file a thing. A
`ShellSession` (`session.rs`) is a `flux-terminal` `Terminal`
behind a lock, the shell's `flux-pty` PTY, a thread that reads
the PTY and feeds the terminal, and a thread that writes to it.
`start` is handed a `flux-shell` `Launch`, a size (`flux-math`'s
`TerminalSize`: the cells, and one cell's pixels), a
`flux-terminal` `TerminalSetup`, what its terminal is made
with, and a wake, a
plain function: it names neither the window nor the engine. The
setup holds the colors its program is answered with when it asks
what a color is, how many lines of scrollback its terminal
keeps and the nonce its marks are read by: the terminal is made with it, and nothing
changes any after. It
takes the `Launch` apart with every field named, so one it gains
stops the build there. It checks the folder and forks the
program on its caller's thread, the one that draws: that is let
stand, as neither waits on the program. Its `StartError` has a
`NoFolder` of its own, taken out of the PTY's error, so whoever
falls back to another folder need not name `flux-pty`; the rest
stays behind `Pty`.
Whoever holds a session is drawing, so nothing it calls waits on
the shell: `latest` takes the lock for one take and gives the
terminal's `Latest`, the frame and whether the shell has ended
under one hold; `resize` is handed a `TerminalSize`, tells the
screen its cells, then tells the PTY the cells the screen really
took and the cell's pixels as they were handed in, in one
telling, so a program is sent one signal for a size that differs
in both; `show` says whether its pane is
on screen; `scroll` moves its pane's view some rows through what
its program wrote (`flux-math`'s `RowsUp`) and `rest` puts the
view back at rest, each `Terminal`'s own under the lock, as a
new size is told, so each waits for one step of the reader at
most, and neither wakes anyone: whoever asked takes the frame
after; `send` queues bytes typed to the shell, and says what
became of them (`Sent`: `Taken`, or `Refused`), at once and
without waiting. One holder is
meant, and the type says so: `resize`, `latest`, `show`,
`scroll` and `rest` take
`&mut self`, as two sizes told at once could reach the PTY out
of order (`send` takes `&self`: its queue keeps the order).
The screen is told cells and never pixels: a size that differs
from the last in a cell's pixels alone (a window moved to a
screen of another scale) changes no row, and the take after it
gives no frame for it, as the terminal takes the cells it was
last told as nothing new. What the PTY is told is
made in one place (`told.rs`, `Told`), the one conversion of the
cell's pixels between the renderer and the PTY: each side goes
from `u32` to the PTY's `u16` by `u16::try_from`, and a cell
with a side that does not fit is told as not known both ways (0
by 0), never cut to fit. Where the program is told no pixels
(such a cell, a cell of none, or a screen whose pixels the PTY
cannot keep, which is `flux-pty`'s rule) it is a warning in the
log, once for each cell and not at each new size. The line that
says a shell started names its cells and the cell's pixels. The
reader
(`reader.rs`) reads up to 64 KiB (`STEP_BYTES`, Alacritty's
figure), takes the lock, feeds that one step, lets go, and round
again; it writes nothing itself and reads no clock. The lock
(`fair_lock.rs`, `FairLock`, `std` only) is handed over fairly,
which a `Mutex` alone does not promise: everyone takes a turn
first and gives it up only once they hold the value, so a thread
that waits for the value holds the turn, and the reader, coming
round, stops at the turn. Whoever draws waits for one step at
most. No guard leaves the crate (`shared.rs` takes the lock,
does one thing and lets go), and a lock whose holder panicked is
handed to nobody again: such a session is taken as ended, and
every `latest` of it says so with no frame.
`wakes.rs` says when the wake is called: after a step, once,
and not again until a frame is taken (the take clears it before
it takes, so a read that lands meanwhile wakes again, sometimes
for a frame that already has it); a session not shown is woken
for no step, only for its shell's end. Shown again it is woken
once if its screen changed meanwhile, or if a wake was out when
it was hidden and no frame was taken since: whoever was woken
may have taken none, and would never come. One wake too many is
a take that finds nothing; one too few is a stale screen. The
contract: a wake is answered by a take, whether or not the pane
is shown, and whoever takes keeps the frame, as a take while
hidden has seen what changed. The wake is called on the reader's
thread, and by `show` on its caller's own. What is on its way
to the program goes to the `Outbox` (`outbox.rs`): a queue, and
a thread that writes it to the PTY, so nobody who sends waits on
a write. It is of two kinds: what is typed (`typed`, which
`send` calls) and what the program is answered, where
the cursor is or what a color is (`answer`, which the reader
calls with all that one step of the terminal's `feed` gave
back, a color's answer among the screen's own, so a flood of
questions about colors waits under the bound for answers as
any other does). Both go
through the one queue, so all of it is written in the order
sent, and each send in one piece, as a program sent part of an
answer would read the rest as typed. What waits to be written
has a bound, and each kind its own (`waiting.rs`, `Waiting`, a
count of bytes; `MOST_TYPED_BYTES` and `MOST_ANSWER_BYTES`,
1 MiB each), so neither crowds out the other: with one bound
for both, a paste still unread would have the answer a program
then asks for refused, and the program would wait for it for
ever, and a flood of questions would have every key refused. A
send is taken, whole, while less than its kind's bound waits,
and refused, whole, once the bound or more does. So what waits
is never more than the two bounds and one send of each kind,
no send is cut, and one larger than its bound (a paste) is
taken whenever the program keeps up. Whether there is room and
the taking of it are one step of one number, so two senders at
once cannot both take the last of it, and whoever sends takes
no lock and never waits: not on the queue, which has no bound
of its own, and not on a count, which the thread changes after
a write and never holds across one. A send is written in as
many writes as the PTY takes it in, and what each write took
stops waiting then, so a large send counts for less as it goes
and what is typed meanwhile is refused only while a bound's
worth truly waits. A write that is interrupted is tried again.
A send refused is dropped. Nothing tries it again. `typed` says
which it was (`Sent`), and `send` hands that on, `#[must_use]`:
whoever pasted says a paste refused on screen (`flux-engine`),
and a key's answer is let go by name. `Taken` is taken to be
written, not written: a send taken and then dropped with the
queue at the thread's end is still `Taken`. A send of no bytes
is `Taken`, as there was nothing to refuse. An answer's refusal
is told to nobody. A refusal is also a warning in the log, in its kind's own
words (the program is not reading what is typed; the program
asks and does not read its answers), once: a refusal is not
said again until a send has been taken while less than half
the bound waits, which is itself said once, at debug, as sends
taken again. Between half and the bound, sends are taken and refused
with nothing said, as a program that reads slowly sits at the
bound and would else be a warning for each send written. No
line says a byte of what was sent, or how many. The thread ends
when every sender is gone, or at the first write the PTY
refuses or takes none of; what waits then is dropped, and a
send after that is refused, which is said once, at debug. The
end is marked on every way out of the thread, a panic among
them (`MarksTheEnd`, as the reader's `SaysTheEnd`): else what
waited would stay counted, and every send after would be
refused as too much waiting. A send counted and queued in the
moment between a refused write and that mark is dropped with
the queue, unsaid. A send of no bytes is not queued. What is
accepted, and not solved. A write refused part way through a
send has already given the program its first part. Order is
kept, so a key typed behind what waits for a program that reads
nothing waits its turn, Ctrl+C among them, and once the bound
of what is typed is reached it is dropped with the rest. Only
the bytes are counted, so many tiny sends cost more than their
bytes: a mebibyte of eight-byte answers is on the order of ten
megabytes of allocations, by reckoning and not measured, which
is bounded and not counted. Every answer from one step of the
reader is one send, so those are taken or refused together.
And a write waits for as long as the PTY is open and unread: a
job that keeps it open after its shell has gone keeps the
thread in its write, which is for the step that closes panes.
At the end of what
the program writes the reader says the shell has ended, to the
terminal and under the lock (`Terminal::end`), so the take that
says the end has all that was read before it, and wakes, shown
or not. Dropping the session hangs the shell up and
joins nothing: the reader reads on to the shell's own end,
feeding nothing and waking nobody, and the writer ends with it:
one held in a write, with megabytes waiting behind it, is
refused that write once the shell and its jobs have gone (seen
on a Mac: an input/output error), and what waited is dropped.
A shell that ends by itself is reaped when its session is
dropped, not before. The engine holds one for each pane
(`flux-engine`'s `shell_sessions.rs`).
Its tests that need no PTY are `tests/flux_shellsession_tests.rs`
(what it may name, no clock, no guard in its public face); those
that start `/bin/sh` on a real PTY are `tests/pty.rs`, two of
them of the pixels: the shell's program reads from the system
the screen's pixels it was started with and each new size's,
those of a size that differs in the cell alone and none where
the cell is too large; and a size that differs in a cell's
pixels alone signals the program. One is of the colors: the
shell's program asks its background and reads the one the
session was started with, ended by a bell as it asked, and
asks a gray of the 256 and reads it ended by ST
(`flux-testpty`'s script for the first). One is of the view:
after a flood, a view scrolled ten rows up is taken as the
lines ten before the screen's, a scroll of none gives no
frame, and at rest it is the screen again. Those at
the foot of its files are of what is not public: the lock (two
threads, counted in the holder's steps and not in time), the
wakes, the reader's loop on made-up bytes, what waits, what a
PTY is told of a size, and the
outbox (a made-up PTY held in its write and let go by the test,
so what is taken and refused is counted and not timed). The
`prompt` example starts `/bin/sh` in a folder of its own, with a
made-up cell, and prints its screen as text.
