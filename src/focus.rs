//! The focus timer, 25 minutes unless it is changed. It works from the clock, so sleeping the PC can't make it drift.
use std::time::{Duration, Instant};

pub struct Focus {
    length: Duration,
    ends: Option<Instant>,
    spent: Duration,
}

impl Focus {
    pub fn new(minutes: u32) -> Self {
        Self { length: Duration::from_secs(minutes as u64 * 60), ends: None, spent: Duration::ZERO }
    }
    pub fn on(&self) -> bool {
        self.ends.is_some()
    }
    pub fn left(&self, now: Instant) -> Duration {
        self.ends.map_or(self.length - self.spent, |e| e.saturating_duration_since(now))
    }
    /// How much of the time is left, from 1 to 0.
    pub fn part(&self, now: Instant) -> f32 {
        self.left(now).as_secs_f32() / self.length.as_secs_f32()
    }
    pub fn toggle(&mut self, now: Instant) {
        let left = self.left(now);
        match self.ends.take() {
            Some(_) => self.spent = self.length - left,
            None => self.ends = Some(now + left),
        }
    }
    pub fn reset(&mut self) {
        (self.ends, self.spent) = (None, Duration::ZERO);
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
        let mut f = Focus::new(25);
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
        assert_eq!(Focus::new(99).digits(t), [9, 9, 0, 0]);
    }
}
