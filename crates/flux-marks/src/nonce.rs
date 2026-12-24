use std::fmt::{self, Debug, Formatter};

use crate::constants::NONCE_BYTES;

// What one pane's shell signs its marks with: a password, sent whole
// in each of them, and no signature worked out from what a mark says.
// So whoever sees one mark can forge any. It keeps out text sent to
// the screen by whoever has not seen one: a hostile file, a far
// machine's banner. It does not keep out a program running as the
// same user, nor a recording of this pane's own raw output played
// back in it. It is made of a fixed count of bytes, so there is none
// that is empty or short enough to guess.
#[derive(Clone, PartialEq, Eq)]
pub struct Nonce(String);

impl Nonce {
    #[must_use]
    pub fn new(random: [u8; NONCE_BYTES]) -> Self {
        Self(format!("{:032x}", u128::from_be_bytes(random)))
    }

    // As the shell is handed it and writes it in each mark.
    #[must_use]
    pub fn as_text(&self) -> &str {
        &self.0
    }

    pub(crate) fn is(&self, signature: &[u8]) -> bool {
        self.0.as_bytes() == signature
    }
}

impl Debug for Nonce {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("Nonce(hidden)")
    }
}
