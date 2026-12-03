//! The watcher's decisions, free of Wayland, D-Bus and processes.

use std::time::{Duration, Instant};

/// Exit code of a saver that closed normally on input.
pub const NORMAL_CLOSE: i32 = 0;
/// How long a saver may keep running after the compositor reports activity.
const KILL_AFTER: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Idle,
    Active,
    InhibitChanged(bool),
    SaverExited { normal: bool },
    Tick,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    StartSaver,
    KillSaver,
    Lock,
}

pub struct Watch {
    lock_on_close: bool,
    idle: bool,
    inhibited: bool,
    running: bool,
    /// When the compositor reported activity while the saver was running.
    active_since: Option<Instant>,
}

impl Watch {
    pub fn new(lock_on_close: bool) -> Watch {
        Watch { lock_on_close, idle: false, inhibited: false, running: false, active_since: None }
    }

    pub fn set_lock(&mut self, on: bool) {
        self.lock_on_close = on;
    }

    fn try_start(&mut self) -> Vec<Action> {
        if self.idle && !self.inhibited && !self.running {
            self.running = true;
            vec![Action::StartSaver]
        } else {
            vec![]
        }
    }

    pub fn handle(&mut self, now: Instant, ev: Event) -> Vec<Action> {
        match ev {
            Event::Idle => {
                self.idle = true;
                self.try_start()
            }
            Event::Active => {
                self.idle = false;
                if self.running {
                    self.active_since = Some(now);
                }
                vec![]
            }
            Event::InhibitChanged(on) => {
                self.inhibited = on;
                self.try_start()
            }
            Event::SaverExited { normal } => {
                self.running = false;
                self.active_since = None;
                if !normal && self.lock_on_close { vec![Action::Lock] } else { vec![] }
            }
            Event::Tick => match self.active_since {
                Some(t) if self.running && now - t >= KILL_AFTER => {
                    self.active_since = None;
                    vec![Action::KillSaver]
                }
                _ => vec![],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t0: Instant, ms: u64) -> Instant {
        t0 + Duration::from_millis(ms)
    }

    #[test]
    fn idle_starts_saver() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        assert_eq!(w.handle(t, Event::Idle), vec![Action::StartSaver]);
    }

    #[test]
    fn inhibited_idle_waits_then_starts_on_release() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        assert!(w.handle(t, Event::InhibitChanged(true)).is_empty());
        assert!(w.handle(t, Event::Idle).is_empty());
        assert_eq!(w.handle(t, Event::InhibitChanged(false)), vec![Action::StartSaver]);
    }

    #[test]
    fn release_while_active_does_nothing() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        w.handle(t, Event::InhibitChanged(true));
        assert!(w.handle(t, Event::InhibitChanged(false)).is_empty());
    }

    #[test]
    fn no_second_saver() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        w.handle(t, Event::Idle);
        assert!(w.handle(t, Event::Idle).is_empty());
        w.handle(t, Event::InhibitChanged(true));
        assert!(w.handle(t, Event::InhibitChanged(false)).is_empty());
    }

    #[test]
    fn kills_if_still_running_after_2s() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        w.handle(t, Event::Idle);
        assert!(w.handle(at(t, 100), Event::Active).is_empty());
        assert!(w.handle(at(t, 1100), Event::Tick).is_empty());
        assert_eq!(w.handle(at(t, 2200), Event::Tick), vec![Action::KillSaver]);
        assert!(w.handle(at(t, 2500), Event::Tick).is_empty());
    }

    #[test]
    fn exit_before_deadline_no_kill() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        w.handle(t, Event::Idle);
        w.handle(at(t, 100), Event::Active);
        w.handle(at(t, 300), Event::SaverExited { normal: true });
        assert!(w.handle(at(t, 3000), Event::Tick).is_empty());
    }

    #[test]
    fn crash_locks_when_enabled() {
        let t = Instant::now();
        let mut w = Watch::new(true);
        w.handle(t, Event::Idle);
        assert_eq!(w.handle(t, Event::SaverExited { normal: false }), vec![Action::Lock]);
    }

    #[test]
    fn crash_no_lock_when_disabled() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        w.handle(t, Event::Idle);
        assert!(w.handle(t, Event::SaverExited { normal: false }).is_empty());
    }

    #[test]
    fn normal_exit_no_lock() {
        let t = Instant::now();
        let mut w = Watch::new(true);
        w.handle(t, Event::Idle);
        assert!(w.handle(t, Event::SaverExited { normal: true }).is_empty());
    }

    #[test]
    fn active_then_idle_again_starts_new() {
        let t = Instant::now();
        let mut w = Watch::new(false);
        w.handle(t, Event::Idle);
        w.handle(at(t, 100), Event::Active);
        w.handle(at(t, 200), Event::SaverExited { normal: true });
        assert_eq!(w.handle(at(t, 9000), Event::Idle), vec![Action::StartSaver]);
    }
}
