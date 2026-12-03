//! Windows: the screensaver, monitor names and display-off sync. Pure logic is
//! built everywhere so Linux runs its tests; Windows API calls are Windows-only.

pub mod monitors;
pub mod plan;
#[cfg(windows)]
pub mod saver;
