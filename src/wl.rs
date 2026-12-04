//! Small Wayland helpers: listing monitors with their ids.

use smithay_client_toolkit::output::{OutputHandler, OutputInfo, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, QueueHandle};

pub use crate::monitor::Monitor;

/// The id used in the config for a monitor.
pub fn monitor_id(info: &OutputInfo) -> String {
    format!("{} {}", info.make.trim(), info.model.trim()).trim().to_string()
}

/// List connected monitors (short-lived Wayland connection).
pub fn list_outputs() -> Result<Vec<Monitor>, String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("no Wayland display: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<Lister>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let mut st = Lister { registry: RegistryState::new(&globals), outputs: OutputState::new(&globals, &qh) };
    // Two round trips: outputs are announced, then their details arrive.
    for _ in 0..2 {
        queue.roundtrip(&mut st).map_err(|e| e.to_string())?;
    }
    Ok(st
        .outputs
        .outputs()
        .filter_map(|o| st.outputs.info(&o))
        .map(|i| monitor_from(&i))
        .collect())
}

pub fn monitor_from(i: &OutputInfo) -> Monitor {
    let (width, height) = i
        .modes
        .iter()
        .find(|m| m.current)
        .map(|m| (m.dimensions.0.max(0) as u32, m.dimensions.1.max(0) as u32))
        .unwrap_or((0, 0));
    Monitor { id: monitor_id(i), connector: i.name.clone().unwrap_or_default(), width, height }
}

struct Lister {
    registry: RegistryState,
    outputs: OutputState,
}

impl OutputHandler for Lister {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ProvidesRegistryState for Lister {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_dispatch2!(Lister);
delegate_registry!(Lister);

/// The Wayland features the screensaver needs: (protocol name, what it is for).
pub const NEEDED: [(&str, &str); 2] = [
    ("zwlr_layer_shell_v1", "drawing over every screen"),
    ("ext_idle_notifier_v1", "knowing when you are idle"),
];

/// The needed features missing from a compositor's list of globals.
pub fn missing_features(interfaces: &[String]) -> Vec<(&'static str, &'static str)> {
    NEEDED.into_iter().filter(|(name, _)| !interfaces.iter().any(|i| i == name)).collect()
}

/// How the screensaver runs on this desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    /// Layer shell plus idle notify (COSMIC, KDE Plasma 6, Sway, Hyprland, niri).
    LayerShell,
    /// GNOME: Mutter's idle monitor on the session bus.
    Gnome,
}

/// Pick the mode from the compositor's globals and whether GNOME's idle monitor is on the bus.
pub fn pick_mode(interfaces: &[String], gnome_idle_on_bus: bool) -> Result<Mode, String> {
    let missing = missing_features(interfaces);
    if missing.is_empty() {
        return Ok(Mode::LayerShell);
    }
    if gnome_idle_on_bus {
        return Ok(Mode::Gnome);
    }
    let list: Vec<String> = missing.iter().map(|(n, why)| format!("{n} ({why})")).collect();
    Err(format!("the compositor lacks {}", list.join(" and ")))
}

/// True when GNOME's idle monitor is on the session bus.
pub fn gnome_idle_on_bus() -> bool {
    std::process::Command::new("busctl")
        .args(["--user", "--timeout=2", "status", "org.gnome.Mutter.IdleMonitor"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Check the running desktop: the mode to run in, else the reason it is unsupported.
pub fn desktop_mode() -> Result<Mode, String> {
    let conn = Connection::connect_to_env().map_err(|_| "no Wayland session (X11?)".to_string())?;
    let (globals, _queue) = registry_queue_init::<Lister>(&conn).map_err(|e| e.to_string())?;
    let names: Vec<String> = globals.contents().clone_list().into_iter().map(|g| g.interface).collect();
    // Only probe the bus when layer shell is not enough, so those desktops spawn no busctl.
    let gnome = !missing_features(&names).is_empty() && gnome_idle_on_bus();
    pick_mode(&names, gnome)
}

/// What `--check` prints when the desktop is not supported.
pub fn unsupported_message(reason: &str) -> String {
    format!(
        "This desktop is not supported: {reason}.\n\
         ASCII Glow needs a Wayland desktop: COSMIC, KDE Plasma 6, Sway, Hyprland, niri or GNOME.\n\
         X11 sessions are not supported."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_present_is_supported() {
        let have: Vec<String> = ["wl_compositor", "zwlr_layer_shell_v1", "ext_idle_notifier_v1"].map(String::from).to_vec();
        assert!(missing_features(&have).is_empty());
    }

    #[test]
    fn gnome_like_lists_both() {
        let have: Vec<String> = ["wl_compositor", "wl_seat"].map(String::from).to_vec();
        let names: Vec<&str> = missing_features(&have).iter().map(|m| m.0).collect();
        assert_eq!(names, vec!["zwlr_layer_shell_v1", "ext_idle_notifier_v1"]);
    }

    #[test]
    fn message_names_reason_and_desktops() {
        let m = unsupported_message("no Wayland session (X11?)");
        assert!(m.contains("no Wayland session (X11?)"), "{m}");
        assert!(m.contains("KDE Plasma") && m.contains("GNOME"), "{m}");
        assert!(m.contains("X11") && !m.contains("GNOME and X11 sessions are not supported"), "{m}");
    }

    #[test]
    fn picks_the_mode() {
        let both: Vec<String> = ["wl_compositor", "zwlr_layer_shell_v1", "ext_idle_notifier_v1"].map(String::from).to_vec();
        assert_eq!(pick_mode(&both, false), Ok(Mode::LayerShell));
        assert_eq!(pick_mode(&both, true), Ok(Mode::LayerShell));
        let gnome = vec!["wl_compositor".to_string()];
        assert_eq!(pick_mode(&gnome, true), Ok(Mode::Gnome));
        assert!(pick_mode(&gnome, false).unwrap_err().contains("zwlr_layer_shell_v1"));
        let half = vec!["zwlr_layer_shell_v1".to_string()];
        assert_eq!(pick_mode(&half, true), Ok(Mode::Gnome));
        assert!(pick_mode(&half, false).is_err());
    }

    #[test]
    fn lists_monitors_when_on_wayland() {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            eprintln!("no Wayland display, skipping");
            return;
        }
        let m = list_outputs().unwrap();
        assert!(!m.is_empty());
        assert!(m.iter().all(|o| !o.id.is_empty() && o.width > 0 && o.height > 0), "{m:?}");
        eprintln!("{m:?}");
    }
}
