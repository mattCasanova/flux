use crate::constants::END_OF_RECORD;
use crate::error::{Unread, What, Why};

// How git's output ended: whoever ran git reads so much of it and no more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Whole,
    Cut,
}

// Each record with its number, from 1. Of output that was cut, the last
// record, which has lost its end, is left out.
pub(crate) fn split(bytes: &[u8], end: End, what: What) -> Result<Vec<(usize, &[u8])>, Unread> {
    let ends = |byte: &u8| *byte == END_OF_RECORD;
    let after_the_last_end = bytes.iter().rposition(ends).map_or(0, |at| at + 1);
    let (whole, rest) = bytes.split_at(after_the_last_end);
    if !rest.is_empty() && end == End::Whole {
        let at = whole.iter().filter(|&byte| ends(byte)).count() + 1;
        return Err(what.unread(at)(Why::EndsInARecord));
    }
    let Some(body) = whole.strip_suffix(&[END_OF_RECORD]) else {
        return Ok(Vec::new());
    };
    let records = body.split(ends).enumerate();
    Ok(records.map(|(at, record)| (at + 1, record)).collect())
}

pub(crate) fn number(digits: &[u8]) -> Result<usize, Why> {
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(Why::NotDigits);
    }
    let sum = digits.iter().try_fold(0_usize, |sum, digit| {
        sum.checked_mul(10)?
            .checked_add(usize::from(digit.wrapping_sub(b'0')))
    });
    sum.ok_or(Why::TooLarge)
}

#[cfg(test)]
mod tests {
    use super::number;
    use crate::error::Why;

    #[test]
    fn a_number_is_decimal_digits_and_nothing_else() {
        assert_eq!(number(b"0"), Ok(0));
        assert_eq!(number(b"1204"), Ok(1204));
        for not_digits in [&b""[..], b"-1", b"+1", b"1 ", b"0x10"] {
            assert_eq!(number(not_digits), Err(Why::NotDigits), "{not_digits:?}");
        }
        assert_eq!(number(b"99999999999999999999999"), Err(Why::TooLarge));
    }
}
