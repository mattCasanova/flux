//! Drawing with the GPU. This is the only crate that names wgpu, and
//! no wgpu type is in its public API.
//!
//! It knows nothing of the window crate: it draws into any window that
//! gives its raw handles (`raw-window-handle`), the one seam between
//! the window and the GPU.

mod color;
mod constants;
mod error;
mod renderer;
mod surface;

pub use color::Color;
pub use error::RenderError;
pub use renderer::Renderer;
