//! The idle watcher: starts the screensaver when the computer is idle.

pub mod dbus;
pub mod gnome;
pub mod inhibit;
mod run;
pub mod watch;

pub use run::run;
