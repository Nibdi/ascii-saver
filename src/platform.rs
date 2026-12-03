//! What differs between Linux and Windows for the settings window: listing
//! monitors, and what Save does besides writing the config.

use crate::config::Config;
use crate::monitor::Monitor;

/// Connected monitors with their ids.
pub fn list_monitors() -> Result<Vec<Monitor>, String> {
    #[cfg(target_os = "linux")]
    return crate::wl::list_outputs();
    #[cfg(windows)]
    return crate::win::monitors::list();
    #[cfg(not(any(target_os = "linux", windows)))]
    return Err("monitor list not supported here".into());
}

/// The note shown after Save. Keeps screen-off in step: COSMIC on Linux, the
/// power plan's display-off on Windows.
pub fn after_save(cfg: &Config) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        use crate::screen_off;
        let ms = cfg.screen_off_ms();
        match screen_off::sync(&screen_off::cosmic_file(), &screen_off::orig_file(), ms) {
            Ok(true) => Some(format!("Saved. COSMIC screen-off set to {} min.", ms / 60_000)),
            Ok(false) if !screen_off::cosmic_file().exists() => Some(format!("Saved. {}", screen_off::not_cosmic_note(ms))),
            Ok(false) => Some("Saved.".into()),
            Err(e) => Some(format!("Saved, but COSMIC screen-off could not be updated: {e}")),
        }
    }
    #[cfg(windows)]
    return Some(crate::win::power::sync_on_save(cfg));
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = cfg;
        Some("Saved.".into())
    }
}
