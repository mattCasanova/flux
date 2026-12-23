use thiserror::Error;

// What the folder would have held, and the variable that could have
// named it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("no {holds} folder: neither {variable} nor HOME names one")]
pub struct NoFolder {
    pub holds: &'static str,
    pub variable: &'static str,
}
