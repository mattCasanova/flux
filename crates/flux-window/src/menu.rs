// The system's menu bar. A Mac has one; elsewhere Flux has none, as
// in the old Flux: on Linux the menu crate would pull in GTK. Either
// way `install` gives back a `MenuBar` to keep, so the loop that
// keeps it is one loop.
#[cfg(target_os = "macos")]
mod mac;
#[cfg(not(target_os = "macos"))]
mod none;

#[cfg(target_os = "macos")]
pub(crate) use mac::{MenuBar, install};
#[cfg(not(target_os = "macos"))]
pub(crate) use none::{MenuBar, install};
