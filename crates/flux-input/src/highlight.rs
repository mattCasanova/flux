//! A command line split into the parts worth coloring: the command,
//! its options, strings, variables, the signs that join commands.
//!
//! Text in, a list of parts out. It knows quoting and the signs
//! `| & ; ( ) < >`, and that the word after `|`, `&&` or `;` is a
//! command again. It is not a shell parser and does not try to be:
//! loops, here-documents and nested `$( … )` get these plain rules.
//! It never runs anything and never looks at the disk; whether a
//! command exists or a path is there is for the caller to say.

/// What a part of the line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A whole bare word where a command goes.
    Command,
    /// A whole bare word that is an argument: maybe a path.
    Argument,
    /// A word that starts with `-`.
    Option,
    /// A quoted stretch, quotes included; an open one runs to the end.
    String,
    /// `$name`, `${…}`, `$(`…`)`'s sign: a variable or the like.
    Variable,
    /// `|`, `&&`, `;`, `>` and their kin.
    Operator,
    /// `#` to the end of the line.
    Comment,
    /// `NAME=value` before a command, and bare pieces of a word that
    /// also has quotes or variables in it.
    Plain,
}

/// A part: characters `start..end` of the line (counted in
/// characters, not bytes), and what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Index of the part's first character.
    pub start: usize,
    /// Index one past the part's last character.
    pub end: usize,
    /// What the part is; the caller colors it by this.
    pub kind: Kind,
}

/// Words after which the next word is a command too.
const BEFORE_A_COMMAND: [&str; 20] = [
    "sudo",
    "env",
    "time",
    "command",
    "exec",
    "nohup",
    "xargs",
    "builtin",
    "noglob",
    "nocorrect",
    "doas",
    "{",
    "if",
    "then",
    "else",
    "elif",
    "while",
    "until",
    "do",
    "!",
];

const fn is_operator(c: char) -> bool {
    matches!(c, '|' | '&' | ';' | '(' | ')' | '<' | '>')
}

/// Split `line` into its parts, in order. Whitespace is in no part.
#[must_use]
pub fn parts(line: &str) -> Vec<Part> {
    let chars: Vec<char> = line.chars().collect();
    let mut line = Line {
        chars: &chars,
        out: Vec::new(),
        command_next: true,
        heredoc: false,
    };
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == '\n' {
            if line.heredoc {
                break;
            }
            line.command_next = true;
            i += 1;
        } else if c.is_whitespace() {
            i += 1;
        } else if c == '#' {
            i = line.comment(i);
        } else if is_operator(c) {
            i = line.operator(i);
        } else {
            i = line.word(i);
        }
    }
    line.unmark_function_names();
    line.out
}

/// A line being split: its characters, the parts found so far, and
/// what is known of where in a command the next word stands.
struct Line<'a> {
    chars: &'a [char],
    out: Vec<Part>,
    /// The next bare word is a command.
    command_next: bool,
    /// A here-document has been opened on this line: what follows the
    /// line is its text, not commands.
    heredoc: bool,
}

impl Line<'_> {
    /// Take the comment starting at `start`; returns where it ends.
    fn comment(&mut self, start: usize) -> usize {
        let end = self
            .chars
            .iter()
            .skip(start)
            .position(|c| *c == '\n')
            .map_or(self.chars.len(), |at| start + at);
        self.out.push(Part {
            start,
            end,
            kind: Kind::Comment,
        });
        end
    }

    /// Take the run of signs starting at `start`; returns where it
    /// ends.
    fn operator(&mut self, start: usize) -> usize {
        let mut end = start;
        while self.chars.get(end).copied().is_some_and(is_operator) {
            end += 1;
        }
        self.out.push(Part {
            start,
            end,
            kind: Kind::Operator,
        });
        let sign = text(self.chars, start, end);
        self.heredoc |= sign.starts_with("<<") && !sign.starts_with("<<<");
        let before = start
            .checked_sub(1)
            .and_then(|at| self.chars.get(at).copied());
        self.command_next = command_follows(&sign, before);
        end
    }

    /// Take the word starting at `start`; returns where it ends.
    fn word(&mut self, start: usize) -> usize {
        let mut word = read_word(self.chars, start);
        if !word.cut_at_command {
            let text = text(self.chars, start, word.end);
            self.name_pieces(&text, &mut word.pieces);
        }
        self.out.append(&mut word.pieces);
        word.end
    }

    /// Say what a word (its `text`, its `pieces`) is by where it
    /// stands: a command, an option, an argument. Only a word that is
    /// one bare piece is any of these.
    fn name_pieces(&mut self, text: &str, pieces: &mut [Part]) {
        if !self.command_next {
            if let Some(only) = whole_bare(pieces) {
                only.kind = if text.starts_with('-') {
                    Kind::Option
                } else {
                    Kind::Argument
                };
            }
            return;
        }
        // `NAME=value` before the command is not the command.
        if is_assignment(text) {
            return;
        }
        // An option between `sudo` and its command (`sudo -u me ls`).
        // Whether it takes a word of its own cannot be known, so
        // which later word is the command cannot either: none is
        // marked as one, and so none can be called missing.
        if text.starts_with('-')
            && let Some(only) = whole_bare(pieces)
        {
            only.kind = Kind::Option;
            self.command_next = false;
            return;
        }
        if let Some(only) = whole_bare(pieces) {
            only.kind = Kind::Command;
        }
        self.command_next = BEFORE_A_COMMAND.contains(&text);
    }

    /// `name()`: a function being made, not a command being run.
    fn unmark_function_names(&mut self) {
        let mut each = self.out.iter_mut().peekable();
        while let Some(part) = each.next() {
            if let Some(next) = each.peek()
                && part.kind == Kind::Command
                && part.end == next.start
                && text(self.chars, next.start, next.end).starts_with("()")
            {
                part.kind = Kind::Plain;
            }
        }
    }
}

/// Whether the word after the signs `sign` is a command. `before` is
/// the character just ahead of them.
fn command_follows(sign: &str, before: Option<char>) -> bool {
    if sign == "()" {
        // A function's body comes next.
        return true;
    }
    if !sign.contains('(') {
        // After a redirect comes a file; after the rest, a command.
        return !(sign.contains('<') || sign.contains('>') || sign.contains(')'));
    }
    // What opens a group of commands: `(` on its own, or after `$`,
    // `<` or `>`. Stuck to a word it is something else — an array
    // (`a=(1 2)`), a function (`f()`) — and doubled it is arithmetic
    // (`((x++))`, `$((1+2))`).
    match sign {
        "(" => before.is_none_or(|c| c.is_whitespace() || is_operator(c) || c == '$'),
        // `<(sort a)`, `| (cd x; ls)` written tight, and so on.
        _ => sign.ends_with('(') && !sign.ends_with("(("),
    }
}

/// Characters `start..end` of the line, as text.
fn text(chars: &[char], start: usize, end: usize) -> String {
    chars.iter().take(end).skip(start).collect()
}

/// The word's one piece, if it is a single bare piece and nothing
/// else.
fn whole_bare(pieces: &mut [Part]) -> Option<&mut Part> {
    match pieces {
        [only] if only.kind == Kind::Plain => Some(only),
        _ => None,
    }
}

/// True for `NAME=value` (`x+=1` and `arr[2]=x` are assignments
/// too).
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        let name = name.strip_suffix('+').unwrap_or(name);
        let name = match name.split_once('[') {
            Some((name, index)) if index.ends_with(']') => name,
            _ => name,
        };
        !name.is_empty()
            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            && !name.starts_with(|c: char| c.is_ascii_digit())
    })
}

/// A word as it was read: its pieces (quoted, variable, or bare) and
/// where it ends.
struct Word {
    pieces: Vec<Part>,
    end: usize,
    /// It stopped at `$(`: the sign is colored; what is inside is a
    /// command line of its own, taken by the caller.
    cut_at_command: bool,
}

/// Read the word starting at `start`.
fn read_word(chars: &[char], start: usize) -> Word {
    let mut pieces: Vec<Part> = Vec::new();
    let mut i = start;
    let mut bare_from = start;
    while let Some(&c) = chars.get(i) {
        if c.is_whitespace() || is_operator(c) {
            break;
        }
        let (kind, end) = match c {
            '\\' => {
                i = (i + 2).min(chars.len());
                continue;
            }
            '\'' | '"' => (Kind::String, quote_end(chars, i, c)),
            '$' => (Kind::Variable, variable_end(chars, i)),
            _ => {
                i += 1;
                continue;
            }
        };
        push_bare(&mut pieces, bare_from, i);
        pieces.push(Part {
            start: i,
            end,
            kind,
        });
        // `$(`: the `$` alone is the variable.
        if c == '$' && end == i + 1 && chars.get(end) == Some(&'(') {
            return Word {
                pieces,
                end,
                cut_at_command: true,
            };
        }
        i = end;
        bare_from = end;
    }
    push_bare(&mut pieces, bare_from, i);
    Word {
        pieces,
        end: i,
        cut_at_command: false,
    }
}

/// Add the bare stretch `from..to` of a word to its pieces, if there
/// is any of it.
fn push_bare(pieces: &mut Vec<Part>, from: usize, to: usize) {
    if to > from {
        pieces.push(Part {
            start: from,
            end: to,
            kind: Kind::Plain,
        });
    }
}

/// Where the quoted stretch opened at `open` by `quote` ends, the
/// closing quote included; an open one runs to the end.
fn quote_end(chars: &[char], open: usize, quote: char) -> usize {
    let mut i = open + 1;
    while let Some(&inside) = chars.get(i)
        && inside != quote
    {
        // In double quotes a backslash guards the next one.
        if quote == '"' && inside == '\\' {
            i += 1;
        }
        i += 1;
    }
    (i + 1).min(chars.len())
}

/// Where the variable whose `$` is at `open` ends: after `${…}`, a
/// name, or one of `$?`, `$$`, `$1`, `$@` and the like. Before `(`
/// it is the `$` alone.
fn variable_end(chars: &[char], open: usize) -> usize {
    let mut i = open + 1;
    if chars.get(i) == Some(&'{') {
        while chars.get(i).is_some_and(|c| *c != '}') {
            i += 1;
        }
        return (i + 1).min(chars.len());
    }
    while chars
        .get(i)
        .is_some_and(|c| c.is_alphanumeric() || *c == '_')
    {
        i += 1;
    }
    if i == open + 1 && chars.get(i).is_some_and(|c| "?$!#@*-".contains(*c)) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    /// The parts of `line` as (text, kind).
    fn split(line: &str) -> Vec<(std::string::String, Kind)> {
        let chars: Vec<char> = line.chars().collect();
        parts(line)
            .into_iter()
            .map(|part| (chars[part.start..part.end].iter().collect(), part.kind))
            .collect()
    }

    fn expect(line: &str, wanted: &[(&str, Kind)]) {
        let got = split(line);
        let wanted: Vec<(std::string::String, Kind)> = wanted
            .iter()
            .map(|(text, kind)| (text.to_string(), *kind))
            .collect();
        assert_eq!(got, wanted, "{line:?}");
    }

    #[test]
    fn a_command_its_options_and_arguments() {
        expect(
            "git commit -m 'a b' --amend src/main.rs",
            &[
                ("git", Command),
                ("commit", Argument),
                ("-m", Option),
                ("'a b'", String),
                ("--amend", Option),
                ("src/main.rs", Argument),
            ],
        );
        expect("  ls  ", &[("ls", Command)]);
        expect("", &[]);
    }

    #[test]
    fn the_word_after_a_joining_sign_is_a_command_again() {
        expect(
            "cat x | grep -i y && echo ok; ls",
            &[
                ("cat", Command),
                ("x", Argument),
                ("|", Operator),
                ("grep", Command),
                ("-i", Option),
                ("y", Argument),
                ("&&", Operator),
                ("echo", Command),
                ("ok", Argument),
                (";", Operator),
                ("ls", Command),
            ],
        );
        // After a redirect comes a file, not a command.
        expect(
            "make 2> err.log",
            &[
                ("make", Command),
                ("2", Argument),
                (">", Operator),
                ("err.log", Argument),
            ],
        );
        expect("a\nb", &[("a", Command), ("b", Command)]);
    }

    #[test]
    fn words_before_the_real_command() {
        expect(
            "FOO=1 BAR='x y' sudo env ls -l",
            &[
                ("FOO=1", Plain),
                ("BAR=", Plain),
                ("'x y'", String),
                ("sudo", Command),
                ("env", Command),
                ("ls", Command),
                ("-l", Option),
            ],
        );
        // An option of `sudo`'s own: which word is the command is
        // not known, and none is claimed.
        expect(
            "sudo -u me ls",
            &[
                ("sudo", Command),
                ("-u", Option),
                ("me", Argument),
                ("ls", Argument),
            ],
        );
    }

    #[test]
    #[expect(
        clippy::literal_string_with_formatting_args,
        reason = "`${x:-1}` is shell syntax under test, not a format string"
    )]
    fn strings_variables_and_comments() {
        expect(
            r#"echo "a $HOME b" ${x:-1}/bin $? # done | not"#,
            &[
                ("echo", Command),
                (r#""a $HOME b""#, String),
                ("${x:-1}", Variable),
                ("/bin", Plain),
                ("$?", Variable),
                ("# done | not", Comment),
            ],
        );
        // An open quote runs to the end; a guarded quote does not close.
        expect(
            r#"echo "a \" b"#,
            &[("echo", Command), (r#""a \" b"#, String)],
        );
        expect("echo 'open", &[("echo", Command), ("'open", String)]);
        expect(r"ls a\ b", &[("ls", Command), (r"a\ b", Argument)]);
        // What is inside `$(` is a command line of its own.
        expect(
            "echo $(date +%s)",
            &[
                ("echo", Command),
                ("$", Variable),
                ("(", Operator),
                ("date", Command),
                ("+%s", Argument),
                (")", Operator),
            ],
        );
    }

    /// The words a line claims are commands.
    fn commands(line: &str) -> Vec<std::string::String> {
        split(line)
            .into_iter()
            .filter(|(_, kind)| *kind == Command)
            .map(|(text, _)| text)
            .collect()
    }

    #[test]
    fn what_is_not_a_command_is_not_claimed_as_one() {
        // Arrays, arithmetic, other assignments, a function made.
        assert_eq!(commands("a=(1 2 3)"), [""; 0]);
        assert_eq!(commands("echo $((1+2))"), ["echo"]);
        assert_eq!(commands("((x++))"), [""; 0]);
        assert_eq!(commands("x+=1 arr[2]=y ls"), ["ls"]);
        assert_eq!(commands("foo() { ls }"), ["{", "ls"]);
        assert_eq!(
            commands("if true; then ls; else pwd; fi"),
            ["if", "true", "then", "ls", "else", "pwd", "fi"]
        );
        // Groups of commands still are.
        assert_eq!(commands("(cd x && make)"), ["cd", "make"]);
        assert_eq!(commands("echo $(date) <(sort a)"), ["echo", "date", "sort"]);
        // The text of a here-document is not commands.
        assert_eq!(commands("cat <<EOF\nhello world\nEOF"), ["cat"]);
        assert_eq!(commands("cat <<<x\nls"), ["cat", "ls"]);
    }

    #[test]
    fn positions_are_in_characters_and_nothing_overlaps() {
        let line = "écho 'ünï' | wc -l # ✓";
        let found = parts(line);
        assert_eq!((found[0].start, found[0].end), (0, 4));
        assert_eq!((found[1].start, found[1].end), (5, 10));
        let count = line.chars().count();
        let mut at = 0;
        for part in &found {
            assert!(part.start >= at && part.end > part.start && part.end <= count);
            at = part.end;
        }
    }

    #[test]
    fn odd_ends_do_not_panic() {
        for line in [
            "\\", "$", "${", "\"", "'", "a\\", "$(", "|", ">>", "a=", "=a", "-",
        ] {
            let found = parts(line);
            let count = line.chars().count();
            assert!(found.iter().all(|part| part.end <= count), "{line:?}");
        }
    }
}
