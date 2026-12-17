//! A file's name written into the command line so that the shell
//! reads it back as that name and nothing else: escaped where no
//! quote is open, and as the quote needs inside one.

use super::words::Quote;

/// Where a name is written: the quote open where the name starts
/// (after the folder typed before it), and the one open at the
/// cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Context {
    pub(super) at_name: Quote,
    pub(super) at_cursor: Quote,
}

impl Context {
    /// The quote a name is written in: the one open where it
    /// starts, or else the one open at the cursor.
    pub(super) const fn style(self) -> Quote {
        match self.at_name {
            Quote::None => self.at_cursor,
            open @ (Quote::Single | Quote::Double) => open,
        }
    }
}

/// What is left of the word in `after`, the line from the cursor
/// on, for a name written in `style`: up to the first blank that is
/// not escaped, or, inside a quote, up to and with the mark that
/// closes it (nothing, if none does).
///
/// When what is written for the word ends with this, it is replaced
/// too: the end of a name is not written a second time, nor a quote
/// that is closed already.
pub(super) fn rest_of_word(after: &str, style: Quote) -> &str {
    let closes = match style {
        Quote::None => None,
        Quote::Single => Some('\''),
        Quote::Double => Some('"'),
    };
    let mut escaped = false;
    let mut end = None;
    for (at, c) in after.char_indices() {
        if std::mem::take(&mut escaped) {
            continue;
        }
        match closes {
            Some(mark) if c == mark => end = Some(at + c.len_utf8()),
            None if matches!(c, ' ' | '\t' | '\n') => end = Some(at),
            // Not in single quotes, where a backslash is itself.
            _ => escaped = c == '\\' && style != Quote::Single,
        }
        if end.is_some() {
            break;
        }
    }
    let Some(end) = end else {
        // No quote closes it: nothing after the cursor is the word's.
        return if closes.is_some() { "" } else { after };
    };
    if let Some(rest) = after.get(..end) {
        rest
    } else {
        log::error!(
            "the word after the cursor ends at byte {end}, which is not the start of a character; none of it is replaced"
        );
        ""
    }
}

/// `name` as it is typed in `context`, a slash after it if it is a
/// `folder`.
///
/// The name goes in the quote that is open: the one it starts in,
/// or else the one the user opened while typing it, which is then
/// written before it. After a file the quote is closed. After a
/// folder it is left open, as shells leave it, so the path can be
/// typed on; unless the user had closed it already.
pub(super) fn written(name: &str, folder: bool, context: Context) -> String {
    let style = context.style();
    let mark = mark(style);
    let mut out = String::new();
    if context.at_name == Quote::None {
        out.push_str(mark);
    }
    for c in name.chars() {
        encode(&mut out, c, style);
    }
    if folder {
        out.push('/');
    }
    let stays_open = folder && context.at_cursor != Quote::None;
    if !stays_open {
        out.push_str(mark);
    }
    out
}

/// Why a path is not typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The name is not text, or holds a line break, a tab, an escape
    /// or another control character: each is a key to a shell or a
    /// program, and would act where it was meant to be read.
    Name,
    /// The name is not plain, and the line before the cursor holds a
    /// backtick or `$'`, which the line is not read through: the
    /// quote open at the cursor is not known.
    Line,
}

/// The text that types `path` at the cursor, between `before` and
/// `after`: one word the shell reads back as that path.
///
/// Escaped where no quote is open, and a space after it. In the
/// quote open at the cursor, written as that quote needs, then
/// closed and a space; but if `after` closes the quote, with neither,
/// so the cursor stays before the user's own mark. A quote that holds
/// a word already is closed and opened again first, to keep the two
/// apart. Nothing that was typed is replaced.
///
/// After a backtick or `$'` anywhere in `before`, only a plain name is
/// typed, as it is.
///
/// # Errors
///
/// Why the path cannot be typed (there).
pub fn path_as_typed(before: &str, after: &str, path: &std::path::Path) -> Result<String, Refusal> {
    let name = super::listing::typeable(path.as_os_str()).ok_or(Refusal::Name)?;
    if before.contains('`') || before.contains("$'") {
        // The scan does not follow either, so its quote is not
        // trusted; a plain name is itself wherever it stands.
        return if name.chars().all(is_plain) {
            Ok(format!("{name} "))
        } else {
            Err(Refusal::Line)
        };
    }
    let open = super::words::quote_at_end(before);
    if open != Quote::None && !rest_of_word(after, open).is_empty() {
        return Ok(in_closed_quote(before, &name, open));
    }
    let context = Context {
        at_name: open,
        at_cursor: open,
    };
    let mut text = written(&name, false, context);
    text.push(' ');
    Ok(text)
}

/// `name` written in the quote `open` at the end of `before`, which
/// a mark after the cursor closes: with no closing mark of its own.
/// If the quote holds anything already, it is closed, and opened
/// again after a space.
fn in_closed_quote(before: &str, name: &str, open: Quote) -> String {
    let mark = mark(open);
    // Empty: the mark that opened it is the last thing typed.
    let empty = before
        .strip_suffix(mark)
        .is_some_and(|rest| super::words::quote_at_end(rest) == Quote::None);
    let mut text = String::new();
    if !empty {
        text.push_str(mark);
        text.push(' ');
        text.push_str(mark);
    }
    for c in name.chars() {
        encode(&mut text, c, open);
    }
    text
}

/// The mark that opens and closes `style`.
const fn mark(style: Quote) -> &'static str {
    match style {
        Quote::None => "",
        Quote::Single => "'",
        Quote::Double => "\"",
    }
}

/// Write `c` so that it is read as itself inside `style`.
fn encode(out: &mut String, c: char, style: Quote) {
    match style {
        // Every character but the ones known to be plain has a
        // backslash: what a shell does with the rest (blanks,
        // quotes, `$`, `;`, `*`, `~`, `!`, `#`…) differs, and a
        // backslash before any of them means the character itself
        // in all of them. Letters and digits never have one: `\n`
        // and the like are escapes in fish.
        Quote::None => {
            if !is_plain(c) {
                out.push('\\');
            }
            out.push(c);
        }
        // Nothing is special but the quote itself, which cannot be
        // written inside: close, an escaped quote, open again.
        Quote::Single => {
            if c == '\'' {
                out.push_str("'\\''");
            } else {
                out.push(c);
            }
        }
        Quote::Double => match c {
            '\\' | '"' | '$' | '`' => {
                out.push('\\');
                out.push(c);
            }
            // bash and zsh, at a prompt, read `!` in double quotes
            // as history, and bash keeps a backslash put before it.
            // Outside the quotes `\!` is `!` in every shell: close,
            // write it there, open again.
            '!' => out.push_str("\"\\!\""),
            c => out.push(c),
        },
    }
}

/// Whether `c` is itself to every shell, wherever it stands in a
/// word.
fn is_plain(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '_' | '-' | '.' | '/' | ',' | ':' | '@' | '%' | '+')
        || (!c.is_ascii() && c.is_alphabetic())
}
