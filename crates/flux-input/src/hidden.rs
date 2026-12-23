use std::fmt::{self, Debug, Formatter};

// Typed text as a log may show it: how long it is, in characters.
pub(crate) struct Hidden<'typed>(pub(crate) &'typed str);

impl Debug for Hidden<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "hidden, length {}", self.0.chars().count())
    }
}

// A place in typed text, counted in bytes, as a log may show it:
// that there is one. Beside the count of characters it would say
// how many bytes each is, and so which alphabet.
pub(crate) struct HiddenPlace;

impl Debug for HiddenPlace {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}
