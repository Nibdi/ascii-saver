//! Apps that asked over D-Bus (org.freedesktop.ScreenSaver.Inhibit) to keep
//! the screensaver away, counted per bus sender.

use std::collections::HashMap;

#[derive(Default)]
pub struct Inhibitors {
    /// sender -> (count, app name)
    by_sender: HashMap<String, (u32, String)>,
}

impl Inhibitors {
    pub fn inhibit(&mut self, sender: &str, app: &str) {
        let e = self.by_sender.entry(sender.to_string()).or_insert((0, app.to_string()));
        e.0 += 1;
    }

    pub fn uninhibit(&mut self, sender: &str) {
        if let Some(e) = self.by_sender.get_mut(sender) {
            e.0 = e.0.saturating_sub(1);
            if e.0 == 0 {
                self.by_sender.remove(sender);
            }
        }
    }

    /// The sender left the bus (exited or crashed): forget all its inhibits.
    pub fn name_lost(&mut self, sender: &str) {
        self.by_sender.remove(sender);
    }

    pub fn active(&self) -> bool {
        !self.by_sender.is_empty()
    }

    pub fn apps(&self) -> Vec<String> {
        let mut v: Vec<String> = self.by_sender.values().map(|e| e.1.clone()).collect();
        v.sort();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_inactive() {
        assert!(!Inhibitors::default().active());
    }

    #[test]
    fn inhibit_then_uninhibit() {
        let mut i = Inhibitors::default();
        i.inhibit(":1.5", "firefox");
        assert!(i.active());
        assert_eq!(i.apps(), vec!["firefox".to_string()]);
        i.uninhibit(":1.5");
        assert!(!i.active());
    }

    #[test]
    fn counts_per_sender() {
        let mut i = Inhibitors::default();
        i.inhibit(":1.5", "steam");
        i.inhibit(":1.5", "steam");
        i.uninhibit(":1.5");
        assert!(i.active());
    }

    #[test]
    fn name_lost_clears_sender() {
        let mut i = Inhibitors::default();
        i.inhibit(":1.5", "game");
        i.inhibit(":1.5", "game");
        i.name_lost(":1.5");
        assert!(!i.active());
    }

    #[test]
    fn uninhibit_unknown_is_harmless() {
        let mut i = Inhibitors::default();
        i.uninhibit(":1.9");
        i.name_lost(":1.9");
        assert!(!i.active());
    }
}
