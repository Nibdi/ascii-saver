//! Windows saver decisions that need no window: what each monitor shows, and
//! pointer positions in screen space (each window reports its own).

use crate::config::Config;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Role {
    Animate,
    Black,
    Skip,
}

/// Ticked monitors animate; the rest are black when blanking is on, else left alone.
pub fn role(cfg: &Config, id: &str) -> Role {
    if cfg.animates(id) {
        Role::Animate
    } else if cfg.blank_other_outputs {
        Role::Black
    } else {
        Role::Skip
    }
}

/// A pointer position inside a window, in screen coordinates.
pub fn screen_point(window_pos: (i32, i32), local: (f64, f64)) -> (f64, f64) {
    (window_pos.0 as f64 + local.0, window_pos.1 as f64 + local.1)
}

/// Whether a window of w x h can have a GPU surface (the device's largest
/// texture side is `max`). A window can briefly report a wrong size while it
/// moves to a monitor with another scale (seen: 300% TV, 3x too big).
pub fn surface_fits(w: u32, h: u32, max: u32) -> bool {
    w > 0 && h > 0 && w <= max && h <= max
}

/// The nearest size that does fit.
pub fn clamp_size(w: u32, h: u32, max: u32) -> (u32, u32) {
    (w.clamp(1, max), h.clamp(1, max))
}

/// The last few input and window events, written to the log when a key
/// closes the saver, to find where an unexpected key came from.
pub struct RecentEvents {
    items: std::collections::VecDeque<(u128, String)>,
    cap: usize,
}

impl RecentEvents {
    pub fn new(cap: usize) -> RecentEvents {
        RecentEvents { items: std::collections::VecDeque::with_capacity(cap), cap }
    }

    /// `ms`: time since the saver started.
    pub fn push(&mut self, ms: u128, text: String) {
        if self.items.len() == self.cap {
            self.items.pop_front();
        }
        self.items.push_back((ms, text));
    }

    pub fn lines(&self) -> Vec<String> {
        self.items.iter().map(|(ms, t)| format!("{:.2} s {t}", *ms as f64 / 1000.0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dismiss::Dismiss;
    use std::time::{Duration, Instant};

    fn cfg(ticked: &[&str], blank: bool) -> Config {
        let mut c = Config::default();
        c.saver_outputs = ticked.iter().map(|s| s.to_string()).collect();
        c.blank_other_outputs = blank;
        c
    }

    #[test]
    fn ticked_animates() {
        assert_eq!(role(&cfg(&["OLED"], true), "OLED"), Role::Animate);
        assert_eq!(role(&cfg(&[], true), "anything"), Role::Animate);
    }

    #[test]
    fn unticked_black_when_blanking() {
        assert_eq!(role(&cfg(&["OLED"], true), "TV"), Role::Black);
    }

    #[test]
    fn unticked_skipped_without_blanking() {
        assert_eq!(role(&cfg(&["OLED"], false), "TV"), Role::Skip);
    }

    #[test]
    fn screen_point_adds_window_origin() {
        assert_eq!(screen_point((3440, 0), (10.0, 20.0)), (3450.0, 20.0));
        assert_eq!(screen_point((-1920, 100), (5.0, 5.0)), (-1915.0, 105.0));
    }

    #[test]
    fn crossing_monitors_is_not_a_jump() {
        let t = Instant::now();
        let later = t + Duration::from_secs(1);
        let mut d = Dismiss::new(t);
        let (x1, y1) = screen_point((0, 0), (3439.0, 700.0));
        let (x2, y2) = screen_point((3440, 0), (1.0, 700.0));
        assert!(!d.pointer(later, x1, y1));
        assert!(!d.pointer(later, x2, y2), "2 px across the border must not close it");
        let (x3, y3) = screen_point((3440, 0), (60.0, 700.0));
        assert!(d.pointer(later, x3, y3), "a real move still closes it");
    }

    #[test]
    fn surface_size_limits() {
        assert!(surface_fits(3840, 2160, 8192));
        assert!(!surface_fits(11520, 6480, 8192), "300% scaled TV seen on Windows");
        assert!(!surface_fits(0, 1080, 8192));
        assert_eq!(clamp_size(11520, 6480, 8192), (8192, 6480));
        assert_eq!(clamp_size(0, 0, 8192), (1, 1));
    }

    #[test]
    fn recent_events_keep_the_last_few() {
        let mut r = RecentEvents::new(3);
        for i in 0..5 {
            r.push(i * 100, format!("e{i}"));
        }
        assert_eq!(r.lines(), vec!["0.20 s e2", "0.30 s e3", "0.40 s e4"]);
    }
}
