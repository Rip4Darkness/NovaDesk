//! The 25 minute focus timer. It works from the clock, so sleeping the PC can't make it drift.
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_secs(25 * 60);

#[derive(Default)]
pub struct Focus {
    ends: Option<Instant>,
    spent: Duration,
}

impl Focus {
    pub fn on(&self) -> bool {
        self.ends.is_some()
    }
    pub fn left(&self, now: Instant) -> Duration {
        self.ends.map_or(LONG - self.spent, |e| e.saturating_duration_since(now))
    }
    pub fn toggle(&mut self, now: Instant) {
        let left = self.left(now);
        match self.ends.take() {
            Some(_) => self.spent = LONG - left,
            None => self.ends = Some(now + left),
        }
    }
    pub fn reset(&mut self) {
        *self = Focus::default();
    }
    /// True once, when the time runs out.
    pub fn finished(&mut self, now: Instant) -> bool {
        let over = self.ends.is_some_and(|e| e <= now);
        if over {
            self.reset();
        }
        over
    }
    pub fn digits(&self, now: Instant) -> [i32; 4] {
        // Rounded up, so it starts at 25:00 and only shows 00:00 when it is over.
        let seconds = self.left(now).as_millis().div_ceil(1000) as i32;
        [seconds / 600, seconds / 60 % 10, seconds % 60 / 10, seconds % 10]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_pauses_and_ends_once() {
        let t = Instant::now();
        let after = |s| t + Duration::from_secs(s);
        let mut f = Focus::default();
        assert_eq!(f.digits(t), [2, 5, 0, 0]);
        f.toggle(t);
        assert_eq!(f.digits(after(61)), [2, 3, 5, 9]);
        f.toggle(after(61));
        assert_eq!(f.digits(after(900)), [2, 3, 5, 9]);
        f.toggle(after(900));
        assert!(!f.finished(after(900 + 1438)));
        assert!(f.finished(after(900 + 1439)));
        assert!(!f.finished(after(5000)));
        assert_eq!(f.digits(after(5000)), [2, 5, 0, 0]);
    }
}
