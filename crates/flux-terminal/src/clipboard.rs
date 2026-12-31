use std::mem;

use flux_paneframe::{ClipboardAsk, NotRead};
use flux_screenbuffer::OSC_BETWEEN_PARTS;

use crate::constants::{CLIPBOARD, CLIPBOARDS, COPY_MOST, QUESTION};

// What an OSC asks of the clipboard: `52`, which clipboard, and the text in
// base64 or `?`. None for an OSC that is no ask of it. This reads the ask
// and decides nothing.
//
// Which clipboard is a run of letters, each a place the text may go. Flux
// has one, the system's: `c` names it, and so here do `p` and `s` (the
// selections of X11, which a Mac has not) and no letter at all. An ask that
// names only other places (`q`, the cut buffers `0` to `7`) is not carried
// out.
pub(crate) fn asked(payload: &[u8]) -> Option<ClipboardAsk> {
    let parts: Vec<&[u8]> = payload.split(|byte| *byte == OSC_BETWEEN_PARTS).collect();
    if parts.first() != Some(&CLIPBOARD.as_bytes()) {
        return None;
    }
    let [_, which, body] = parts[..] else {
        return Some(ClipboardAsk::Unreadable(NotRead::Parts(parts.len())));
    };
    let is_ours = which.is_empty() || which.iter().any(|letter| CLIPBOARDS.contains(letter));
    Some(if !is_ours {
        ClipboardAsk::Unreadable(NotRead::NoClipboard)
    } else if body == QUESTION {
        ClipboardAsk::Read
    } else {
        written(body)
    })
}

fn written(encoded: &[u8]) -> ClipboardAsk {
    // Counted before it is decoded: an ask too long is not worth the
    // memory. Four digits of base64 are three bytes.
    if digits(encoded).len() * 3 / 4 > COPY_MOST {
        return ClipboardAsk::TooLong;
    }
    let Some(decoded) = base64(encoded) else {
        return ClipboardAsk::Unreadable(NotRead::NotBase64);
    };
    match String::from_utf8(decoded) {
        Ok(text) => ClipboardAsk::Write(text),
        Err(_) => ClipboardAsk::Unreadable(NotRead::NotText),
    }
}

// Without the `=` it may end with.
const fn digits(encoded: &[u8]) -> &[u8] {
    let mut digits = encoded;
    while let [rest @ .., b'='] = digits {
        digits = rest;
    }
    digits
}

// Standard base64, with its padding or without.
pub(crate) fn base64(encoded: &[u8]) -> Option<Vec<u8>> {
    let digits = digits(encoded);
    if encoded.len() - digits.len() > 2 || digits.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    let (mut held, mut bits) = (0_u32, 0_u32);
    for byte in digits {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6_u32) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            // Fewer than `bits` bits are held between two digits, so what
            // is above the low `bits` is one byte. Were it ever more, the
            // text is refused, and no wrong byte written.
            out.push(u8::try_from(held >> bits).ok()?);
            held &= (1_u32 << bits) - 1;
        }
    }
    Some(out)
}

// What programs have asked of the clipboard and no take has given yet,
// oldest first. Of the writes among them only the last holds its text: a
// program that writes without end, with nobody taking, costs the memory of
// one write.
#[derive(Debug, Default)]
pub(crate) struct Copies {
    asked: Vec<ClipboardAsk>,
    last_write: Option<usize>,
}

impl Copies {
    pub(crate) fn asked(&mut self, ask: ClipboardAsk) {
        if matches!(ask, ClipboardAsk::Write(_)) {
            let earlier = self.last_write.replace(self.asked.len());
            if let Some(earlier) = earlier.and_then(|at| self.asked.get_mut(at)) {
                *earlier = ClipboardAsk::Replaced;
            }
        }
        self.asked.push(ask);
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.asked.is_empty()
    }

    pub(crate) fn take(&mut self) -> Vec<ClipboardAsk> {
        self.last_write = None;
        mem::take(&mut self.asked)
    }
}

#[cfg(test)]
mod tests {
    use super::base64;

    #[test]
    fn base64_is_read_with_its_padding_or_without_and_nothing_else_is() {
        assert_eq!(base64(b"Rmx1eA=="), Some(b"Flux".to_vec()));
        assert_eq!(base64(b"Rmx1eA"), Some(b"Flux".to_vec()));
        assert_eq!(base64(b""), Some(Vec::new()));
        assert_eq!(base64(b"+/+/"), Some(vec![0xfb, 0xff, 0xbf]));
        for not_base64 in [&b"Rm x1"[..], b"Q", b"??", b"QQ===", b"Rm\xffx"] {
            assert_eq!(base64(not_base64), None, "{not_base64:?}");
        }
    }
}
