//! Resize debounce: act on a size only after it has been stable for a while.

use std::time::{Duration, Instant};

pub struct Debounce {
    wait: Duration,
    pending: Option<(Instant, (u32, u32))>,
}

impl Debounce {
    pub fn new(wait: Duration) -> Debounce {
        Debounce { wait, pending: None }
    }

    /// Record a new size seen at `now`.
    pub fn push(&mut self, now: Instant, size: (u32, u32)) {
        self.pending = Some((now, size));
    }

    /// The settled size, once `wait` has passed since the last push; then cleared.
    pub fn poll(&mut self, now: Instant) -> Option<(u32, u32)> {
        match self.pending {
            Some((t, size)) if now.duration_since(t) >= self.wait => {
                self.pending = None;
                Some(size)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Duration = Duration::from_millis(500);

    #[test]
    fn nothing_before_wait() {
        let t = Instant::now();
        let mut d = Debounce::new(W);
        d.push(t, (100, 50));
        assert_eq!(d.poll(t + Duration::from_millis(499)), None);
    }

    #[test]
    fn last_size_after_wait_then_cleared() {
        let t = Instant::now();
        let mut d = Debounce::new(W);
        d.push(t, (100, 50));
        d.push(t + Duration::from_millis(300), (3440, 1440));
        assert_eq!(d.poll(t + Duration::from_millis(700)), None);
        assert_eq!(d.poll(t + Duration::from_millis(800)), Some((3440, 1440)));
        assert_eq!(d.poll(t + Duration::from_millis(900)), None);
    }
}
