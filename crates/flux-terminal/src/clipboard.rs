//! A program's requests of the system clipboard (OSC 52).
//!
//! `ESC ] 52 ; c ; <text in base64> BEL` asks the terminal to put
//! text on the clipboard: it is how a program copies from the far
//! side of `ssh`, or from inside `tmux`. With `?` in place of the
//! text it asks what the clipboard holds.
//!
//! This file reads the request: its parts in, what was asked out.
//! It decides nothing. Whether a program may write is the app's to
//! say, and no program may read.

/// The most text one request may carry: this many bytes, counted
/// once it is out of base64.
pub const MOST_BYTES: usize = 1024 * 1024;

/// What a program asked of the clipboard.
#[derive(Clone, PartialEq, Eq)]
pub enum ClipboardAsk {
    /// Put this text on the clipboard.
    Write(String),
    /// Say what the clipboard holds.
    Read,
    /// Text of this many bytes, which is more than [`MOST_BYTES`].
    /// It was not taken out of its base64.
    TooLong(usize),
    /// Not a request that could be carried out: the words say why.
    Unreadable(String),
}

/// Without the text: what a program copies may be private, and is
/// kept out of the log.
impl std::fmt::Debug for ClipboardAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Write(text) => write!(f, "Write({} bytes)", text.len()),
            Self::Read => f.write_str("Read"),
            Self::TooLong(bytes) => write!(f, "TooLong({bytes} bytes)"),
            Self::Unreadable(why) => write!(f, "Unreadable({why})"),
        }
    }
}

/// What an OSC 52 asks, from its parts as the parser cut them at
/// each `;`: `52`, which clipboard, and the text or `?`.
///
/// Which clipboard is a run of letters, each one a place the text
/// may go. Flux has one place, the system clipboard: `c` names it,
/// and so here do `p` and `s` (the selections of X11, which macOS
/// has not) and no letter at all. A request that names only other
/// places (`q`, the cut buffers `0` to `7`) is not carried out.
pub(crate) fn asked(parts: &[&[u8]]) -> ClipboardAsk {
    let [_, which, body] = parts else {
        return ClipboardAsk::Unreadable(format!(
            "it has {} parts, not the three of `52;c;text`",
            parts.len()
        ));
    };
    let ours = which.is_empty() || which.iter().any(|b| matches!(b, b'c' | b'p' | b's'));
    if !ours {
        return ClipboardAsk::Unreadable("it names no clipboard Flux has (c, p or s)".into());
    }
    if *body == b"?" {
        return ClipboardAsk::Read;
    }
    let encoded = match std::str::from_utf8(body) {
        Ok(encoded) => encoded,
        Err(e) => return ClipboardAsk::Unreadable(format!("its text is not base64: {e}")),
    };
    // Counted before it is decoded: a request too long is not worth
    // the memory. Four digits of base64 are three bytes.
    let bytes = encoded.trim_end_matches('=').len() * 3 / 4;
    if bytes > MOST_BYTES {
        return ClipboardAsk::TooLong(bytes);
    }
    let Some(decoded) = crate::status::base64(encoded) else {
        return ClipboardAsk::Unreadable("its text is not base64".into());
    };
    match String::from_utf8(decoded) {
        Ok(text) => ClipboardAsk::Write(text),
        Err(e) => ClipboardAsk::Unreadable(format!("its text is not UTF-8: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(body: &str) -> ClipboardAsk {
        let parts: Vec<&[u8]> = body.split(';').map(str::as_bytes).collect();
        asked(&parts)
    }

    fn unreadable(body: &str) -> String {
        match ask(body) {
            ClipboardAsk::Unreadable(why) => why,
            other => panic!("{body:?} was read as {other:?}"),
        }
    }

    #[test]
    fn text_in_base64_is_a_write_with_or_without_padding() {
        let write = |text: &str| ClipboardAsk::Write(text.into());
        assert_eq!(ask("52;c;Rmx1eA=="), write("Flux"));
        assert_eq!(ask("52;c;Rmx1eA"), write("Flux"));
        assert_eq!(ask("52;c;w6kg4pyT"), write("é ✓"));
        // No text: the clipboard is emptied, as xterm does.
        assert_eq!(ask("52;c;"), write(""));
    }

    /// `c`, `p`, `s` and no letter all name the one clipboard, alone
    /// or among others; letters that name only other places do not.
    #[test]
    fn the_clipboard_is_named_by_c_p_s_or_nothing() {
        for which in ["c", "p", "s", "", "pc", "q0s", "c0"] {
            assert_eq!(
                ask(&format!("52;{which};QQ==")),
                ClipboardAsk::Write("A".into()),
                "{which:?}"
            );
        }
        for which in ["q", "0", "x7", "C"] {
            let why = unreadable(&format!("52;{which};QQ=="));
            assert_eq!(
                why, "it names no clipboard Flux has (c, p or s)",
                "{which:?}"
            );
            // Not a read either.
            assert!(unreadable(&format!("52;{which};?")).contains("no clipboard"));
        }
    }

    #[test]
    fn a_question_mark_is_a_read() {
        assert_eq!(ask("52;c;?"), ClipboardAsk::Read);
        assert_eq!(ask("52;;?"), ClipboardAsk::Read);
        // `?` in base64 is no question.
        assert_eq!(ask("52;c;Pw=="), ClipboardAsk::Write("?".into()));
    }

    #[test]
    fn what_is_not_base64_or_not_text_is_unreadable_and_says_why() {
        assert_eq!(unreadable("52;c;Rm x1"), "its text is not base64");
        assert_eq!(unreadable("52;c;Q"), "its text is not base64");
        assert_eq!(unreadable("52;c;??"), "its text is not base64");
        let not_text = unreadable("52;c;/w==");
        assert!(
            not_text.starts_with("its text is not UTF-8: "),
            "{not_text}"
        );
        let raw: [&[u8]; 3] = [b"52", b"c", b"Rm\xffx"];
        let ClipboardAsk::Unreadable(why) = asked(&raw) else {
            panic!("bytes that are not text were read");
        };
        assert!(why.starts_with("its text is not base64: "), "{why}");
    }

    #[test]
    fn a_request_with_too_few_or_too_many_parts_is_unreadable() {
        for (body, parts) in [("52", 1), ("52;c", 2), ("52;c;QQ==;QQ==", 4)] {
            assert_eq!(
                unreadable(body),
                format!("it has {parts} parts, not the three of `52;c;text`")
            );
        }
    }

    /// The cap is on the bytes that come out of the base64: the most
    /// is taken, one more is not, and what is refused is counted
    /// without being decoded.
    #[test]
    fn text_of_the_most_bytes_is_a_write_and_one_more_is_too_long() {
        let request = |bytes: usize| {
            let tail = ["", "QQ==", "QUE="][bytes % 3];
            format!("52;c;{}{tail}", "QUFB".repeat(bytes / 3))
        };
        assert_eq!(MOST_BYTES, 1_048_576);
        assert_eq!(
            ask(&request(MOST_BYTES)),
            ClipboardAsk::Write("A".repeat(MOST_BYTES))
        );
        assert_eq!(
            ask(&request(MOST_BYTES + 1)),
            ClipboardAsk::TooLong(MOST_BYTES + 1)
        );
        // Not decoded: this is not base64 at all.
        assert_eq!(
            ask(&format!("52;c;{}", "!".repeat(4 * MOST_BYTES))),
            ClipboardAsk::TooLong(3 * MOST_BYTES)
        );
    }

    #[test]
    fn the_text_is_not_in_what_is_printed_of_a_request() {
        let printed = |ask: ClipboardAsk| format!("{ask:?}");
        assert_eq!(
            printed(ClipboardAsk::Write("secret".into())),
            "Write(6 bytes)"
        );
        assert_eq!(printed(ClipboardAsk::Read), "Read");
        assert_eq!(printed(ClipboardAsk::TooLong(9)), "TooLong(9 bytes)");
        assert_eq!(
            printed(ClipboardAsk::Unreadable("why".into())),
            "Unreadable(why)"
        );
    }
}
