use crate::constants::ESCAPE;
use crate::error::Fault;

// A byte that is not printable ASCII should have come escaped. One
// that did not is a fault of whoever sent it, and the terminal's
// parser drops some of those with no word, so what is left is not
// taken for what was meant.
pub(crate) fn unescaped(escaped: &[u8]) -> Result<Vec<u8>, Fault> {
    let mut bytes = Vec::with_capacity(escaped.len());
    let mut rest = escaped.iter().copied();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            ESCAPE => {
                let high = rest.next().and_then(hex_digit);
                let low = rest.next().and_then(hex_digit);
                let (Some(high), Some(low)) = (high, low) else {
                    return Err(Fault::NotEscaped);
                };
                high * 16 + low
            }
            b' '..=b'~' => byte,
            _ => return Err(Fault::NotEscaped),
        });
    }
    Ok(bytes)
}

const fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}
