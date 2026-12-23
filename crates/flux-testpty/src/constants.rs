// Set by `scripts/check.sh`, so a machine that should open a PTY
// fails when it cannot, instead of skipping every test that needs
// one.
pub(crate) const REQUIRE_PTY: &str = "FLUX_REQUIRE_PTY";

// For a test of what a program on a PTY reads as its terminal's
// size, pixels and all: lines for `/bin/sh` that ask the system, as
// a program does, and write the answer to a file in the folder they
// run in, "rows columns across down" and a line's end, with the
// whole screen's pixels across and down. `stty` prints no pixels on
// a Mac or on Linux, so perl asks, which both have; the number that
// asks is each system's own (`TIOCGWINSZ`). Where there is no perl
// the file says so. It is written under one name and moved to the
// other, so the file a test waits for is never there half-written.
pub const WINDOW_SIZE_SCRIPT: &str = "if command -v perl > /dev/null; then perl -e '$size = \"\\0\" x 8; ioctl(STDIN, $^O eq \"darwin\" ? 0x40087468 : 0x5413, $size) or die \"$!\"; print join(\" \", unpack(\"S4\", $size)), \"\\n\"' > writing; else echo no-perl > writing; fi; mv writing window-size\n";
pub const WINDOW_SIZE_FILE: &str = "window-size";
pub const NO_PERL: &str = "no-perl\n";
