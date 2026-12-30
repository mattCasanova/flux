use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use crate::constants::{BETWEEN_FIELDS, END_OF_LINE, FEWEST_FIELDS, FROM_THE_ROOT};
use crate::error::{Asked, Unasked};

fn first_line(printed: &[u8]) -> &[u8] {
    let mut lines = printed.split(|byte| *byte == END_OF_LINE);
    lines.next().unwrap_or_default()
}

// The shell a record names: its last field. Only that field leaves here.
pub(crate) fn shell_of(printed: &[u8], what: Asked) -> Result<PathBuf, Unasked> {
    let fields = first_line(printed).split(|byte| *byte == BETWEEN_FIELDS);
    let (count, last) = fields.fold((0_usize, None), |(count, _), field| {
        (count.saturating_add(1), Some(field))
    });
    let Some(shell) = last.filter(|_| count >= FEWEST_FIELDS) else {
        return Err(Unasked::Unread { what });
    };
    match shell.first() {
        None => Err(Unasked::NoShell),
        Some(&FROM_THE_ROOT) => Ok(PathBuf::from(OsStr::from_bytes(shell))),
        Some(_) => Err(Unasked::NotFromTheRoot),
    }
}

// The number `id -u` prints, as it is handed on to `getent`.
pub(crate) fn number_of(printed: &[u8]) -> Result<&OsStr, Unasked> {
    let digits = first_line(printed);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(Unasked::Unread {
            what: Asked::Number,
        });
    }
    Ok(OsStr::from_bytes(digits))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use super::{number_of, shell_of};
    use crate::error::{Asked, Unasked};

    #[test]
    fn the_shell_is_the_last_field_of_the_first_line() {
        let of_a_mac = b"me:*:501:20::0:0:A Name:/Users/me:/bin/zsh\nmore:after\n";
        let of_getent = b"me:x:1000:1000:A Name:/home/me:/usr/bin/fish\n";
        for (printed, shell) in [(&of_a_mac[..], "/bin/zsh"), (of_getent, "/usr/bin/fish")] {
            let read = shell_of(printed, Asked::Record);
            assert_eq!(read, Ok(PathBuf::from(shell)));
        }
    }

    #[test]
    fn a_line_that_is_no_record_is_not_read_for_a_shell() {
        let unread = Err(Unasked::Unread { what: Asked::Entry });
        for printed in [&b""[..], b"\n", b"/bin/zsh\n", b"a:b:c:d:e:/bin/zsh\n"] {
            assert_eq!(shell_of(printed, Asked::Entry), unread, "{printed:?}");
        }
        let none = shell_of(b"me:x:1000:1000::/home/me:\n", Asked::Entry);
        assert_eq!(none, Err(Unasked::NoShell));
        let by_name = shell_of(b"me:x:1000:1000::/home/me:zsh\n", Asked::Entry);
        assert_eq!(by_name, Err(Unasked::NotFromTheRoot));
    }

    #[test]
    fn a_number_is_digits_alone() {
        assert_eq!(
            number_of(b"501\n").map(OsStr::as_encoded_bytes),
            Ok(&b"501"[..])
        );
        for printed in [&b""[..], b"\n", b"me\n", b"-1\n", b"50 1\n"] {
            assert!(number_of(printed).is_err(), "{printed:?}");
        }
    }
}
