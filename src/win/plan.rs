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
}
