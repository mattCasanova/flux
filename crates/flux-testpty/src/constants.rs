// Set by `scripts/check.sh`, so a machine that should open a PTY
// fails when it cannot, instead of skipping every test that needs
// one.
pub(crate) const REQUIRE_PTY: &str = "FLUX_REQUIRE_PTY";

// Where a Mac's Homebrew and a Linux put fish, and the oldest that
// Flux's script for it sends marks in, by the first number of its
// version.
pub(crate) const FISH_PLACES: [&str; 4] = [
    "/opt/homebrew/bin/fish",
    "/usr/local/bin/fish",
    "/usr/bin/fish",
    "/bin/fish",
];
pub(crate) const FISH_OLDEST: u32 = 4;
pub(crate) const ASKS_ITS_VERSION: &str = "--version";

// Where a bash may be: a Mac's own, which is 3.2 for good, Homebrew's,
// and a Linux's. More than one is the same program on a Linux whose
// `/bin` is a link.
pub(crate) const BASH_PLACES: [&str; 4] = [
    "/bin/bash",
    "/opt/homebrew/bin/bash",
    "/usr/local/bin/bash",
    "/usr/bin/bash",
];
pub(crate) const SAYS_ITS_VERSION: [&str; 2] = ["-c", "echo ${BASH_VERSINFO[0]}"];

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

// For a test of what a program on a PTY is told a color is: lines
// for `/bin/sh` that ask the terminal its background, as a program
// that picks a light or a dark look does (`OSC 11 ; ?`, ended by a
// bell), and read the answer with the terminal neither echoing it
// nor waiting for a line. An answer is 24 bytes: the OSC's two,
// `11;rgb:`, three channels of four digits with a stroke between
// them, and the bell. It is printed on a row of its own, less its
// first byte, the escape: the row begins with `BACKGROUND_SAID` and
// the channels follow. The bell is printed too, and is no
// character on a screen.
//
// `set +m`, as a Mac's `/bin/sh` that controls jobs now and then
// prints an error of its own as it starts one (`child setpgid`), on
// the row the answer is looked for on.
pub const BACKGROUND_SCRIPT: &str = "set +m; stty raw -echo; printf '\\033]11;?\\007'; answer=$(dd bs=1 count=24 2>/dev/null); stty sane; echo \"got=${answer#?}\"\n";
pub const BACKGROUND_SAID: &str = "got=]11;rgb:";
