//! A connected monitor, as the settings window lists it.

/// A connected monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// "make model", used in `saver_outputs`.
    pub id: String,
    /// Connector name, like DP-4 (may be empty).
    pub connector: String,
    pub width: u32,
    pub height: u32,
}
