//! Where the notch sits along the top edge: 0 is the left corner, 0.5 the centre and 1 the right corner.

/// How close the open notch has to come to a corner or the centre to jump there.
const CORNER: f32 = 48.0;
const CENTRE: f32 = 32.0;

/// The middle of the open notch, measured from the left of the display. `half` is half its width, `gap` what an island leaves free.
pub fn middle(spot: f32, wide: f32, half: f32, gap: f32) -> f32 {
    if spot <= 0.0 {
        half + gap
    } else if spot >= 1.0 {
        wide - half - gap
    } else {
        // The open notch has to fit, so a smaller display or a bigger notch pulls it in.
        (spot * wide).min(wide - half).max(half)
    }
}

/// The spot for a notch that was dragged until its middle is here.
pub fn snap(middle: f32, wide: f32, half: f32) -> f32 {
    if (middle - wide / 2.0).abs() < CENTRE {
        0.5
    } else if middle - half < CORNER {
        0.0
    } else if wide - half - middle < CORNER {
        1.0
    } else {
        middle / wide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_to_the_centre_and_both_corners() {
        let at = |m| snap(m, 1920.0, 319.0);
        assert_eq!((at(940.0), at(330.0), at(-500.0), at(1600.0), at(5000.0)), (0.5, 0.0, 0.0, 1.0, 1.0));
        assert_eq!(at(700.0), 700.0 / 1920.0);
    }

    #[test]
    fn the_open_notch_always_fits() {
        for spot in [0.0, 0.01, 0.3, 0.5, 0.99, 1.0] {
            let m = middle(spot, 1920.0, 319.0, 12.0);
            assert!((319.0..=1920.0 - 319.0).contains(&m), "{spot} {m}");
        }
        assert_eq!(middle(0.0, 1920.0, 319.0, 12.0), 331.0);
        // Too narrow to fit at all: no crash.
        middle(0.5, 500.0, 319.0, 0.0);
    }

    #[test]
    fn stays_where_it_was_dropped() {
        assert_eq!(middle(snap(700.0, 1920.0, 319.0), 1920.0, 319.0, 0.0), 700.0);
    }
}
