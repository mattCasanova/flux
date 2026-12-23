use std::fmt;
use std::sync::Arc;

// How a thread beside the engine asks for the loop to be woken: a
// plain function, the window's `Waker` when Flux runs and a counter
// in a test, so nothing that holds one names the window.
#[derive(Clone)]
pub struct Wake(Arc<dyn Fn() + Send + Sync>);

impl Wake {
    pub fn new<W>(wake: W) -> Self
    where
        W: Fn() + Send + Sync + 'static,
    {
        Self(Arc::new(wake))
    }

    pub fn wake(&self) {
        (self.0)();
    }
}

impl fmt::Debug for Wake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wake").finish_non_exhaustive()
    }
}
