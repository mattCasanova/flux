//! A flag that asks a piece of work to stop.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Asks a job to stop. Whoever wants the work sets it; the work reads
/// it as it goes. Clones share the one flag. The `Cancel` a pool hands
/// its job is also set when the pool closes.
#[derive(Clone, Debug, Default)]
pub struct Cancel {
    own: Arc<AtomicBool>,
    /// The pool's closing flag, in the `Cancel` a worker hands its job.
    closing: Option<Arc<AtomicBool>>,
}

impl Cancel {
    /// Ask the work to stop.
    pub fn cancel(&self) {
        self.own.store(true, Ordering::Release);
    }

    /// Whether the work has been asked to stop: by its own flag, or by
    /// the pool it runs in closing.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.own.load(Ordering::Acquire)
            || self
                .closing
                .as_ref()
                .is_some_and(|closing| closing.load(Ordering::Acquire))
    }

    /// The same flag, also set while `closing` is.
    pub(crate) fn within(&self, closing: &Arc<AtomicBool>) -> Self {
        Self {
            own: Arc::clone(&self.own),
            closing: Some(Arc::clone(closing)),
        }
    }
}
