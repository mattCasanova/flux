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

/// `name` as it is typed in `context`, a slash after it if it is a
/// `folder`.
///
/// The name goes in the quote that is open: the one it starts in,
/// or else the one the user opened while typing it, which is then
/// written before it. After a file the quote is closed. After a
/// folder it is left open, as shells leave it, so the path can be
/// typed on; unless the user had closed it already.
pub(super) fn written(name: &str, folder: bool, context: Context) -> String {
    let style = match context.at_name {
        Quote::None => context.at_cursor,
        open @ (Quote::Single | Quote::Double) => open,
    };
    let mark = match style {
        Quote::None => "",
        Quote::Single => "'",
        Quote::Double => "\"",
    };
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
