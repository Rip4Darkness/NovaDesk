//! Keeps one sound source in step with the picture while recording. Windows sends nothing at all while nothing plays,
//! so the gaps have to be filled with silence of the right length.
use std::collections::VecDeque;

/// Two channels at 48 kHz.
pub const RATE: u64 = 48_000;
/// How much later than it was heard the sound is written, so that it has arrived by then.
pub const LATE: u64 = RATE / 10;
/// Packets come in lumps. Only a hole longer than this is a real one.
const SLACK: u64 = RATE / 20;

#[derive(Default)]
pub struct Track {
    waiting: VecDeque<[f32; 2]>,
    /// How much was handed out. What waits comes right after it.
    done: u64,
}

impl Track {
    /// One that only begins now, so many samples into the recording.
    pub fn from(done: u64) -> Self {
        Track { done, ..Default::default() }
    }

    /// `now`: how far the recording is, in samples, when these arrived.
    pub fn add(&mut self, sound: impl ExactSizeIterator<Item = [f32; 2]>, now: u64) {
        let (end, begin) = (self.done + self.waiting.len() as u64, now.saturating_sub(sound.len() as u64));
        if begin > end + SLACK {
            self.waiting.extend((end..begin).map(|_| [0.0; 2]));
        }
        self.waiting.extend(sound);
        // The sound card's clock runs a little differently from the PC's.
        let most = (now + SLACK * 2).saturating_sub(self.done) as usize;
        if self.waiting.len() > most {
            self.waiting.drain(..self.waiting.len() - most);
        }
    }

    /// Adds the next of it to what the other source gave.
    pub fn mix_into(&mut self, out: &mut [[f32; 2]]) {
        for to in out.iter_mut() {
            let from = self.waiting.pop_front().unwrap_or_default();
            to[0] += from[0];
            to[1] += from[1];
        }
        self.done += out.len() as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(n: usize) -> std::vec::IntoIter<[f32; 2]> {
        vec![[1.0; 2]; n].into_iter()
    }

    #[test]
    fn a_hole_becomes_silence_of_the_same_length() {
        let mut track = Track::default();
        track.add(tone(4800), 4800);
        // Nothing for a second, and then sound again.
        track.add(tone(4800), 57_600);
        let mut out = vec![[0.0; 2]; 57_600];
        track.mix_into(&mut out);
        assert_eq!((out[4799][0], out[4800][0], out[52_799][0], out[52_800][0], out[57_599][0]), (1.0, 0.0, 0.0, 1.0, 1.0));
    }

    #[test]
    fn steady_packets_stay_joined() {
        let mut track = Track::default();
        for i in 1..=100u64 {
            // They arrive up to 10 ms late.
            track.add(tone(480), i * 480 + (i % 3) * 160);
        }
        let mut out = vec![[0.0; 2]; 48_000];
        track.mix_into(&mut out);
        assert!(out.iter().all(|s| s[0] == 1.0));
    }

    #[test]
    fn two_sources_add_up_and_silence_fills_the_rest() {
        let (mut a, mut b) = (Track::default(), Track::default());
        a.add(tone(100), 100);
        b.add(tone(50), 50);
        let mut out = vec![[0.0; 2]; 200];
        a.mix_into(&mut out);
        b.mix_into(&mut out);
        assert_eq!((out[49][0], out[99][0], out[100][0]), (2.0, 1.0, 0.0));
    }
}
