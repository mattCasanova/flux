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

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::NoFolder;

    #[test]
    fn no_folder_says_which_and_what_would_name_one() {
        let error = NoFolder {
            holds: "state",
            variable: "XDG_STATE_HOME",
        };
        assert_eq!(
            error.to_string(),
            "no state folder: neither XDG_STATE_HOME nor HOME names one"
        );
        assert!(error.source().is_none());
    }
}
