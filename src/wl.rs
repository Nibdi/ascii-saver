//! Small Wayland helpers: listing monitors with their ids.

use smithay_client_toolkit::output::{OutputHandler, OutputInfo, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, QueueHandle};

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

#[cfg(test)]
mod tests {
    use super::*;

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
