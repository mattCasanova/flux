use std::error::Error;
use std::fmt;

// What the folder would have held, and the variable that could have
// named it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoFolder {
    pub holds: &'static str,
    pub variable: &'static str,
}

impl fmt::Display for NoFolder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "no {} folder: neither {} nor HOME names one",
            self.holds, self.variable
        )
    }
}

impl Error for NoFolder {}
