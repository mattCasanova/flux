# flux-pty

A PTY with a program on it. The only crate that names
`pty-process` or `rustix`, and neither's types are in its public
API; it names none of Flux's crates, so a size is plain numbers
(`PtySize`: columns, rows, and a cell's width and height in
pixels, 0 where unknown; the screen's pixels are told both ways
or neither, as a program would believe a size with one side
filled in; `tells_pixels` says whether a program on a PTY of
that size is told them, for whoever hands the size over to say
when it is not). `start` is handed a `Start` (program,
the name it is started under, arguments, environment to take out
and to set, folder, size) and gives a `Started`, three values
that can each go to a thread of its own: the `Pty`, a
`PtyReader` (`Read`) and a `PtyWriter` (`Write`). The program is
the leader of a session of its own with the PTY as its
controlling terminal, which `pty-process` does between the fork
and the exec: there is no `unsafe` here. The PTY has its size
before the program starts. An open that lost a race is opened
again, up to 8 tries (`open.rs`): a Mac's kernel answers an open
of a new PTY with its own "open again" (error -6) when another
open took the same one first, 3 times in 8,000 with 16 threads
opening at once, which the tests do. A `StartError` says what failed: a
folder that is not there (`NoFolder`, checked first, the old
Flux's rule: the caller falls back, not this crate), no PTY left
(`NoPty`; a Mac allows about 511), a PTY that did not take its
size (`NoSize`), a program that is not there (`NoProgram`), or
one that did not start (`NotStarted`, with its cause). `Pty::resize` tells the program a new size. The read
side says the end (`Ok(0)`) once the program and all it started
have closed the PTY, on Linux too, where the system says it as
an error. Dropping the `Pty` hangs the program up (`child.rs`,
the old Flux's way): one signal, sent on the dropping thread and
never waited on, and a thread of its own that waits for the
program to end, kills it if it has not within a second (20 tries
50 ms apart, counted, so no clock is read; the old Flux gave
200 ms), and reaps it. Nothing is joined. Whoever holds the read
side reads on to its end after the drop: on a Mac a program
cannot finish ending while its PTY holds what nobody reads. Its
tests that need no PTY are `tests/flux_pty_tests.rs`, among them
that only this crate names the two libraries; those that start
`/bin/sh` on a real PTY are `tests/pty.rs`; those at the foot of
`open.rs` and `size.rs` are of what is not public.
