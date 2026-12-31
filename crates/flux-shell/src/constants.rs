use crate::kind::Kind;

// Each shell Flux has a script for, by its program's file name.
pub(crate) const KINDS: [(&str, Kind); 3] =
    [(ZSH, Kind::Zsh), (FISH, Kind::Fish), (BASH, Kind::Bash)];
pub(crate) const ZSH: &str = "zsh";
pub(crate) const FISH: &str = "fish";
pub(crate) const BASH: &str = "bash";

// The variable every shell's script is handed its nonce in, and takes
// out of the environment before anything else runs.
pub(crate) const NONCE: &str = "FLUX_NONCE";

// zsh's: the folder it reads a person's startup files in, where it is
// not their home.
pub(crate) const ZDOTDIR: &str = "ZDOTDIR";
// The one the person had, where they had one, for Flux's first file to
// put back.
pub(crate) const ZSH_THEIR_ZDOTDIR: &str = "FLUX_ZDOTDIR";
// By the names zsh and the first of the two look for.
pub(crate) const ZSH_FILES: [(&str, &str); 2] = [
    (".zshenv", include_str!("../zsh/zshenv")),
    ("marks.zsh", include_str!("../zsh/marks.zsh")),
];
pub(crate) const FISH_SCRIPT: &str = "marks.fish";
pub(crate) const FISH_FILES: [(&str, &str); 1] =
    [(FISH_SCRIPT, include_str!("../fish/marks.fish"))];
// fish is started with this, and the command that reads the script:
// its own word for reading a file, and the file's path in quotes.
pub(crate) const FISH_INIT: &str = "--init-command";
// And with this: fish 4.1 and later ask their terminal three things at
// each prompt and wait for the answer. A paste that comes while one
// waits is played back ahead of the key before it, and two of them the
// wrong way round (seen in 4.9.3), so a line handed over as the prompt
// opens would be typed in as text. A fish that asks nothing has no such
// wait. One that does not know the word starts all the same.
pub(crate) const FISH_FEATURES: &str = "--features";
pub(crate) const FISH_ASKS_NOTHING: &str = "no-query-term";
pub(crate) const FISH_READS: &[u8] = b"source ";
pub(crate) const FISH_QUOTE: u8 = b'\'';
// Inside those quotes fish reads this before a quote or before itself
// as that one byte, and nothing else as anything but what it is.
pub(crate) const FISH_ESCAPE: u8 = b'\\';

// bash is started with this, and Flux's own startup file: it reads that
// in the place of the person's `.bashrc`, and the file reads theirs.
pub(crate) const BASH_RCFILE: &str = "--rcfile";
pub(crate) const BASH_STARTUP: &str = "bashrc";
// A login bash reads no file it is started with. So one that is to be a
// login shell runs this file first, in the mode in which it reads no
// file of anyone's, and the file starts the shell as that bash can be
// started: it says how.
pub(crate) const BASH_AS_LOGIN: &str = "login.bash";
pub(crate) const BASH_POSIX: &str = "--posix";
pub(crate) const BASH_FILES: [(&str, &str); 3] = [
    (BASH_STARTUP, include_str!("../bash/bashrc")),
    (BASH_AS_LOGIN, include_str!("../bash/login.bash")),
    ("marks.bash", include_str!("../bash/marks.bash")),
];
// What `login.bash` tells Flux's startup file, and nobody else: one a
// shell above left is taken out.
pub(crate) const BASH_SAID: [&str; 2] = ["FLUX_BASH_LOGIN", "FLUX_BASH_ENV"];

// Where zsh and bash keep their histories: the file this names, or each
// one's own in the home folder.
pub(crate) const HISTFILE: &str = "HISTFILE";
pub(crate) const ZSH_HISTORY: &str = ".zsh_history";
pub(crate) const BASH_HISTORY: &str = ".bash_history";

// fish keeps its own in the folder of a person's data, on a Mac too:
// `fish/` there, and a file named for the session, `fish_history` for the
// usual one. `fish_history` is also the variable that names the session.
pub(crate) const DATA_HOME: &str = "XDG_DATA_HOME";
pub(crate) const USUAL_DATA: &str = ".local/share";
pub(crate) const FISH_DATA: &str = "fish";
pub(crate) const FISH_HISTORY: &str = "_history";
pub(crate) const FISH_SESSION: &str = "fish_history";
pub(crate) const FISH_USUAL_SESSION: &str = "default";

// The two keys the script binds in every keymap, for Flux alone to send.
// Each is a CSI sequence of private parameters (`=`), which no terminal
// ends with a `~`: no keyboard sends it and no answer of a terminal is it.
pub(crate) const SUBMIT: &[u8] = b"\x1b[=133;1~";
pub(crate) const HAND_BACK: &[u8] = b"\x1b[=133;2~";
// After either comes what goes with it, and then this. It is a paste's
// end, as zsh reads up to that by itself, and a script cannot read keys as
// fast.
pub(crate) const ENDS_WHAT_IS_SENT: &[u8] = b"\x1b[201~";
// fish's two. It drops a sequence it does not know, zsh's among them, and
// reads no key by a script: so each is a key it can bind, a character no
// keyboard has (U+F0131, U+F0132) sent as a terminal sends a key by its
// number, and then a paste's start. fish hands a whole paste to a function
// of its own, which the script stands in front of. `fish/marks.fish` binds
// the same two.
pub(crate) const FISH_SUBMIT: &[u8] = b"\x1b[983345u\x1b[200~";
pub(crate) const FISH_HAND_BACK: &[u8] = b"\x1b[983346u\x1b[200~";
// Of the printable, what a line is not sent with as it is: the escape, what
// a mark's parts are joined by, and what the script's decoding would read.
pub(crate) const ESCAPED_IN_A_LINE: [u8; 3] = *b"%;\\";

// After each part of what goes with a key, as in a mark.
pub(crate) const ENDS_A_PART: u8 = b';';

// What stands in a log for a value nobody may read there.
pub(crate) const HIDDEN: &str = "hidden";

// The variable a program reads to learn what terminal it is in, and
// the one that says how many colors that terminal draws.
pub(crate) const TERM: &str = "TERM";
pub(crate) const COLORTERM: &str = "COLORTERM";
// The two a program reads to learn which terminal it is in by name,
// and that terminal's version.
pub(crate) const TERM_PROGRAM: &str = "TERM_PROGRAM";
pub(crate) const TERM_PROGRAM_VERSION: &str = "TERM_PROGRAM_VERSION";

// The folder a shell is in, by the way it came there: started with one
// that is no name of where it is, it asks the system, which knows no
// link.
pub(crate) const PWD: &str = "PWD";

// The shell a program in a pane starts when it wants one (an editor's,
// `tmux`'s): the one Flux started there, which need not be the one the
// environment Flux itself was started in names.
pub(crate) const SHELL: &str = "SHELL";

// Every shell is told it is a login shell the same way: it is started
// under its own name with this before it (`-zsh`).
pub(crate) const LOGIN_MARK: &str = "-";

// What is taken out of the environment a shell is handed: what the
// terminal or multiplexer Flux itself was started from says of
// itself. A shell in a pane is in Flux, not in that other one. The
// list is Claude's choice, not the old Flux's, which took nothing
// out. Left in, as the person's own: the folders (`OLDPWD`, `CDPATH`),
// `SHLVL`, the locale, `SSH_AUTH_SOCK` and `GIT_*`.
pub(crate) const TAKEN_OUT: [&str; 19] = [
    // That other terminal's size, and how to draw on it. A size
    // handed on is believed over the PTY's own: bash 3.2, a Mac's
    // `/bin/sh`, never works `COLUMNS` and `LINES` out again, and
    // xterm takes the two out itself. `TERM` is set to Flux's, so a
    // description of another terminal no longer goes with it.
    "COLUMNS",
    "LINES",
    "TERMCAP",
    "TERMINFO",
    "TERMINFO_DIRS",
    // Which of that terminal's sessions this is: with it a Mac's zsh
    // keeps its saved session under that other window's name. Which
    // terminal it is (`TERM_PROGRAM` and its version) is not taken
    // out but set, to Flux's.
    "TERM_SESSION_ID",
    // Which window, pane or session of it this is: a program that
    // reads one of these talks to that other terminal, or believes
    // it is inside a multiplexer it is not in.
    "TMUX",
    "TMUX_PANE",
    "STY",
    "ITERM_SESSION_ID",
    "KITTY_WINDOW_ID",
    "KITTY_PID",
    "WEZTERM_PANE",
    "WEZTERM_UNIX_SOCKET",
    "ALACRITTY_WINDOW_ID",
    "ALACRITTY_SOCKET",
    "GHOSTTY_RESOURCES_DIR",
    "WINDOWID",
    "VTE_VERSION",
];

// The old Flux's: the shell started when `SHELL` names none that can
// be, and the one started when that is not on this machine either
// (a Linux with no zsh). Every Unix has the last.
pub(crate) const FALLBACK_SHELL: &str = "/bin/zsh";
pub(crate) const LAST_SHELL: &str = "/bin/sh";
// A `SHELL` with one of these in it is a path, and one with none a
// name to look for. A byte, as the value need not be text.
pub(crate) const PATH_SEPARATOR: u8 = b'/';
