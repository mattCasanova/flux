use crate::roles::Runner;

// Where no quote is open, each of these ends a word.
pub(crate) const ENDS_A_WORD: [char; 10] = [' ', '\t', '\n', ';', '&', '|', '(', ')', '<', '>'];
// Of those, what may be read with the word it is joined on to.
pub(crate) const NOT_BESIDE_A_NAME: [char; 3] = ['(', '<', '>'];
pub(crate) const ENDS_A_COMMAND: [char; 5] = ['\n', ';', '&', '|', ')'];
// The rest of a sign that joins two commands, after its first character:
// `&&`, `||`, `|&`, and a `case`'s `;;`, `;&` and `;|`.
pub(crate) const JOINS_ON: [&str; 6] = ["&&", "||", "|&", ";;", ";&", ";|"];
// The longest first, as each is looked for in turn.
pub(crate) const REDIRECTIONS: [&str; 10] =
    ["<<<", "<<-", "<<", "<>", "<&", "<", ">>", ">&", ">|", ">"];
// What follows it is up to a line of its own that holds the word after it.
pub(crate) const HERE_TEXT: [&str; 2] = ["<<-", "<<"];
pub(crate) const HERE_TEXT_LESS_ITS_TABS: &str = "<<-";
// A `$` with one of these after it is one of the shell's own variables.
pub(crate) const SHELLS_OWN: &str = "$?!@*#-0123456789";
// What a backslash takes the meaning from inside double quotes.
pub(crate) const ESCAPED_IN_DOUBLE: [char; 4] = ['\\', '"', '$', '`'];
// With any of these in it, where a `${…}` or a sum ends is not told by its
// brackets alone.
pub(crate) const NOT_IN_A_PLAIN_VARIABLE: [char; 7] = ['\'', '"', '\\', '`', '$', '{', '\n'];
pub(crate) const NOT_IN_A_SUM: [char; 6] = ['\'', '"', '\\', '`', ';', '\n'];
// Before any other character a `!` calls back an old command, at a prompt.
pub(crate) const NO_HISTORY_AFTER: [char; 5] = [' ', '\t', '\n', '=', '('];
// A command whose patterns have brackets that nothing opens.
pub(crate) const HAS_PATTERNS: &str = "case";

// Plain to every shell wherever it stands in a word. So is any letter or
// digit, and a letter's accent where it is a character of its own.
pub(crate) const PLAIN_SIGNS: [char; 9] = ['_', '-', '.', '/', ',', ':', '@', '%', '+'];
pub(crate) const ACCENTS: [std::ops::RangeInclusive<char>; 2] =
    ['\u{300}'..='\u{36f}', '\u{3099}'..='\u{309a}'];

// After one of these comes a command.
pub(crate) const KEYWORDS: [&str; 9] = [
    "{", "if", "then", "else", "elif", "while", "until", "do", "!",
];

// What runs the command after it, and which of its own options take the
// word after them for a value: both of the old Flux's lists, with the long
// names of `sudo`'s and `env`'s.
pub(crate) const RUNNERS: [Runner; 12] = [
    Runner {
        name: "sudo",
        letters: "ughpCDRTU",
        long: &["--user", "--group", "--host", "--prompt", "--chdir"],
    },
    Runner {
        name: "doas",
        letters: "uCa",
        long: &[],
    },
    Runner {
        name: "env",
        letters: "uCSP",
        long: &["--unset", "--chdir"],
    },
    Runner {
        name: "time",
        letters: "of",
        long: &[],
    },
    Runner {
        name: "xargs",
        letters: "EIJLnPRSsd",
        long: &[],
    },
    Runner {
        name: "exec",
        letters: "a",
        long: &[],
    },
    Runner {
        name: "nice",
        letters: "n",
        long: &[],
    },
    Runner {
        name: "nohup",
        letters: "",
        long: &[],
    },
    Runner {
        name: "command",
        letters: "",
        long: &[],
    },
    Runner {
        name: "builtin",
        letters: "",
        long: &[],
    },
    Runner {
        name: "noglob",
        letters: "",
        long: &[],
    },
    Runner {
        name: "nocorrect",
        letters: "",
        long: &[],
    },
];
