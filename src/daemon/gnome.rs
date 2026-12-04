//! GNOME has no idle-notify protocol, so the daemon polls Mutter's idle monitor
//! and the session manager's inhibit state over D-Bus (through `busctl`).

use super::watch::Event;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(500);
const LOG_EVERY: Duration = Duration::from_secs(60);
/// `org.gnome.SessionManager.IsInhibited` flag: "inhibit the session going idle".
const INHIBIT_IDLE: &str = "8";

const IDLE_CALL: [&str; 6] = [
    "org.gnome.Mutter.IdleMonitor",
    "/org/gnome/Mutter/IdleMonitor/Core",
    "org.gnome.Mutter.IdleMonitor",
    "GetIdletime",
    "",
    "",
];
const INHIBIT_CALL: [&str; 6] =
    ["org.gnome.SessionManager", "/org/gnome/SessionManager", "org.gnome.SessionManager", "IsInhibited", "u", INHIBIT_IDLE];

/// One poll: a field is `None` when its call failed or could not be parsed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GnomeSample {
    pub idle_ms: Option<u64>,
    pub inhibited: Option<bool>,
}

/// `busctl call` prints `t 12345` for a uint64.
pub fn parse_idletime(out: &str) -> Option<u64> {
    out.trim().strip_prefix("t ")?.trim().parse().ok()
}

/// `busctl call` prints `b true` or `b false`.
pub fn parse_bool(out: &str) -> Option<bool> {
    match out.trim().strip_prefix("b ")?.trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Turns idle-time readings into `Idle` and `Active` events.
#[derive(Default)]
pub struct IdleEdge {
    idle: bool,
}

impl IdleEdge {
    pub fn update(&mut self, idle_ms: u64, threshold_ms: u64) -> Option<Event> {
        let now_idle = idle_ms >= threshold_ms;
        if now_idle == self.idle {
            return None;
        }
        self.idle = now_idle;
        Some(if now_idle { Event::Idle } else { Event::Active })
    }
}

pub fn combine(freedesktop: bool, gnome: bool) -> bool {
    freedesktop || gnome
}

/// The inhibit state from two sources; reports a value only when the combined state flips.
#[derive(Default)]
pub struct InhibitMix {
    freedesktop: bool,
    gnome: bool,
    sent: bool,
}

impl InhibitMix {
    fn flipped(&mut self) -> Option<bool> {
        let now = combine(self.freedesktop, self.gnome);
        (now != self.sent).then(|| {
            self.sent = now;
            now
        })
    }

    pub fn set_freedesktop(&mut self, on: bool) -> Option<bool> {
        self.freedesktop = on;
        self.flipped()
    }

    /// `None` (a failed reading) keeps the last value.
    pub fn set_gnome(&mut self, on: Option<bool>) -> Option<bool> {
        self.gnome = on.unwrap_or(self.gnome);
        self.flipped()
    }
}

/// Lets a message through at most once per `every`.
struct RateLimit {
    every: Duration,
    last: Option<Instant>,
}

impl RateLimit {
    fn allow(&mut self, now: Instant) -> bool {
        if self.last.is_some_and(|t| now.duration_since(t) < self.every) {
            return false;
        }
        self.last = Some(now);
        true
    }
}

/// Run `busctl --user call` and return its stdout, or why it failed.
fn call(args: &[&str; 6]) -> Result<String, String> {
    let mut cmd = std::process::Command::new("busctl");
    // A stuck bus must not block the poll thread for long.
    cmd.args(["--user", "--timeout=2", "call"]);
    cmd.args(args.iter().filter(|a| !a.is_empty()));
    let out = cmd.output().map_err(|e| format!("busctl: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn ask<T>(args: &[&str; 6], parse: fn(&str) -> Option<T>, what: &str, log: &mut RateLimit) -> Option<T> {
    let got = call(args).and_then(|out| parse(&out).ok_or_else(|| format!("unexpected output {:?}", out.trim())));
    match got {
        Ok(v) => Some(v),
        Err(e) => {
            if log.allow(Instant::now()) {
                eprintln!("daemon: GNOME {what} unavailable: {e}");
            }
            None
        }
    }
}

/// Poll GNOME twice a second in a thread; ends when the receiver is gone.
pub fn spawn_poll(tx: Sender<GnomeSample>) {
    std::thread::spawn(move || {
        let mut log = RateLimit { every: LOG_EVERY, last: None };
        loop {
            let sample = GnomeSample {
                idle_ms: ask(&IDLE_CALL, parse_idletime, "idle time", &mut log),
                inhibited: ask(&INHIBIT_CALL, parse_bool, "inhibit state", &mut log),
            };
            if tx.send(sample).is_err() {
                return;
            }
            std::thread::sleep(POLL);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_busctl_output() {
        assert_eq!(parse_idletime("t 12345\n"), Some(12345));
        assert_eq!(parse_idletime("garbage"), None);
        assert_eq!(parse_bool("b true\n"), Some(true));
        assert_eq!(parse_bool("b false"), Some(false));
        assert_eq!(parse_bool(""), None);
    }

    #[test]
    fn idle_edge_fires_on_crossings_only() {
        let mut e = IdleEdge::default();
        assert_eq!(e.update(1_000, 300_000), None);
        assert_eq!(e.update(300_000, 300_000), Some(Event::Idle));
        assert_eq!(e.update(301_000, 300_000), None);
        assert_eq!(e.update(200, 300_000), Some(Event::Active));
        assert_eq!(e.update(100, 300_000), None);
    }

    #[test]
    fn combine_is_or() {
        assert!(!combine(false, false));
        assert!(combine(true, false));
        assert!(combine(false, true));
        assert!(combine(true, true));
    }

    #[test]
    fn inhibit_mix_reports_only_flips() {
        let mut m = InhibitMix::default();
        assert_eq!(m.set_gnome(Some(false)), None);
        assert_eq!(m.set_freedesktop(true), Some(true));
        // Already held by the other source: no change in the combined state.
        assert_eq!(m.set_gnome(Some(true)), None);
        assert_eq!(m.set_freedesktop(false), None);
        assert_eq!(m.set_gnome(Some(false)), Some(false));
        assert_eq!(m.set_gnome(Some(false)), None);
    }

    #[test]
    fn failed_gnome_reading_keeps_last_value() {
        let mut m = InhibitMix::default();
        assert_eq!(m.set_gnome(Some(true)), Some(true));
        assert_eq!(m.set_gnome(None), None);
        assert_eq!(m.set_freedesktop(false), None);
        assert_eq!(m.set_gnome(Some(false)), Some(false));
    }

    #[test]
    fn log_rate_limit_is_once_a_minute() {
        let mut r = RateLimit { every: Duration::from_secs(60), last: None };
        let t = Instant::now();
        assert!(r.allow(t));
        assert!(!r.allow(t + Duration::from_secs(59)));
        assert!(r.allow(t + Duration::from_secs(60)));
    }
}
