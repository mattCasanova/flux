// The old Flux's rules: what is offered folders and no other paths, and what
// is offered branches for its first word.
pub(crate) const TAKE_FOLDERS: [&str; 1] = ["cd"];
pub(crate) const TAKE_BRANCHES: [(&str, &str); 2] = [("git", "checkout"), ("git", "switch")];

pub(crate) const HOME: char = '~';
pub(crate) const SLASH: char = '/';
pub(crate) const FOLDER_ABOVE: &str = "..";
pub(crate) const HIDES: char = '.';
// Before a path that starts its word with one of these, which a command would
// read as an option: `vim +cmd` runs it.
pub(crate) const STARTS_AN_OPTION: [char; 2] = ['-', '+'];
pub(crate) const IN_THIS_FOLDER: &str = "./";

// What a row says it is, in the old Flux's words.
pub(crate) const FOLDER: &str = "Directory";
pub(crate) const FILE: &str = "File";
pub(crate) const LINK: &str = "Link";
pub(crate) const OTHER: &str = "Special";
pub(crate) const BRANCH: &str = "Branch";
pub(crate) const CURRENT_BRANCH: &str = "Checked out";
// The old Flux completed no command's name: this word is Claude's.
pub(crate) const COMMAND: &str = "Command";

// A letter with its accent as one character, which is what a keyboard types,
// and as two, which is how many a Mac's file is named: each row has an
// accent, the letters with it, and those letters without. A letter with two
// accents, and a Korean syllable, are in none.
pub(crate) const ACCENTED: [(char, &str, &str); 17] = [
    ('\u{300}', "àèìòùǹ", "aeioun"),
    ('\u{301}', "áéíóúýćĺńŕśźǵ", "aeiouyclnrszg"),
    ('\u{302}', "âêîôûĉĝĥĵŝŵŷ", "aeioucghjswy"),
    ('\u{303}', "ãñõĩũ", "anoiu"),
    ('\u{304}', "āēīōū", "aeiou"),
    ('\u{306}', "ăĕğĭŏŭй", "aegiouи"),
    ('\u{307}', "ċėġż", "cegz"),
    ('\u{308}', "äëïöüÿё", "aeiouyе"),
    ('\u{30a}', "åů", "au"),
    ('\u{30b}', "őű", "ou"),
    ('\u{30c}', "čďěľňřšťžǎǐǒǔ", "cdelnrstzaiou"),
    ('\u{326}', "șț", "st"),
    ('\u{327}', "çģķļņŗşţ", "cgklnrst"),
    ('\u{328}', "ąęįų", "aeiu"),
    ('\u{31b}', "ơư", "ou"),
    (
        '\u{3099}',
        "がぎぐげござじずぜぞだぢづでどばびぶべぼガギグゲゴザジズゼゾダヂヅデドバビブベボヴ",
        "かきくけこさしすせそたちつてとはひふへほカキクケコサシスセソタチツテトハヒフヘホウ",
    ),
    ('\u{309a}', "ぱぴぷぺぽパピプペポ", "はひふへほハヒフヘホ"),
];
