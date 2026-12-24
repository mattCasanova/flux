# flux-testpty

For the tests that start a program on a PTY, as
`flux-testgpu` is for pixels: `or_skip` is handed what a start
gave and who says whether an error is "this cannot run here" (no
PTY opens, as in Claude Code's sandbox, or the machine has no
zsh). Such an error skips the test and says why, or fails
it where `FLUX_REQUIRE_PTY=1`; any other is handed back for the
test to judge. It names neither the PTY's crate nor the
session's, so both use it, and the engine. It keeps one thing
more for them (`constants.rs`): `WINDOW_SIZE_SCRIPT`, lines for
`/bin/sh` that ask the system what a program's terminal is,
pixels and all, and write the answer to a file
(`WINDOW_SIZE_FILE`: rows, columns, and the whole screen's pixels
across and down). `stty` prints no pixels, so perl asks, which a
Mac and Linux both have; where there is none the file says so
(`NO_PERL`) and the test fails saying why. And
`BACKGROUND_SCRIPT`, lines for `/bin/sh` that ask the terminal
its background (`OSC 11 ; ?`), read the 24 bytes of the answer
with the terminal neither echoing them nor waiting for a line,
and print it on a row that begins with `BACKGROUND_SAID`. Such a test starts `/bin/sh` and
never the person's shell, with a made-up home in a
`flux-testdir` folder, a fixed prompt and no history file, and
waits for a state it names up to a deadline: none sleeps and
hopes. They live in a test program named `pty`, as the pixel
tests live in `capture`. The name is a stand-in until one is
chosen.
