//! The main colours of a picture, for the glow around a song.
use slint::{Color, Rgba8Pixel, SharedPixelBuffer};

/// The two that stand out, neither so bright nor so dark that words on them get hard to read.
pub fn main(from: &SharedPixelBuffer<Rgba8Pixel>) -> [Color; 2] {
    // Every pixel votes for a rough colour, and a vivid one counts more than a grey one.
    let mut votes = vec![([0.0f32; 3], 0.0f32); 512];
    for p in from.as_slice().iter().step_by((from.as_slice().len() / 4096).max(1)) {
        let c = [p.r, p.g, p.b].map(|c| c as f32);
        let (low, high) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
        let weight = 0.15 + (high - low) / 255.0;
        let vote = &mut votes[c.iter().fold(0, |at, c| at * 8 + *c as usize / 32)];
        vote.1 += weight;
        (0..3).for_each(|i| vote.0[i] += c[i] * weight);
    }
    votes.retain(|v| v.1 > 0.0);
    votes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let found: Vec<[f32; 3]> = votes.iter().map(|(sum, weight)| sum.map(|c| c / weight)).collect();
    let Some(one) = found.first() else { return Default::default() };
    let far = |c: &&[f32; 3]| (0..3).map(|i| (c[i] - one[i]).abs()).sum::<f32>() > 120.0;
    let two = found.iter().take(12).find(far).unwrap_or(one);
    [one, two].map(|c| {
        let high = c[0].max(c[1]).max(c[2]).max(1.0);
        let by = high.clamp(70.0, 165.0) / high;
        let [r, g, b] = c.map(|c| (c * by) as u8);
        Color::from_rgb_u8(r, g, b)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vivid_part_wins_over_a_large_grey_one() {
        let mut art = SharedPixelBuffer::<Rgba8Pixel>::new(64, 64);
        for (i, p) in art.make_mut_slice().iter_mut().enumerate() {
            *p = if i % 64 < 24 { Rgba8Pixel::new(250, 20, 40, 255) } else { Rgba8Pixel::new(240, 240, 240, 255) };
        }
        let [one, two] = main(&art);
        assert!(one.red() > 150 && one.green() < 40, "{one:?}");
        assert!(two.red() == two.green() && two.red() <= 165, "{two:?}");
    }
}
