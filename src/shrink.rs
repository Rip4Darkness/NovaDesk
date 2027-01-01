//! Makes pictures smaller without jagged edges.
use slint::{Rgba8Pixel, SharedPixelBuffer};

/// This much of its size. Nothing if it wouldn't get smaller.
pub fn shrink(from: &SharedPixelBuffer<Rgba8Pixel>, by: f32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let size = |all: u32| ((all as f32 * by).round() as u32).max(1);
    let (w, h) = (size(from.width()), size(from.height()));
    if by >= 1.0 || (w, h) == (from.width(), from.height()) {
        return None;
    }
    let full = image::RgbaImage::from_raw(from.width(), from.height(), from.as_bytes().to_vec())?;
    let mut small = image::imageops::resize(&full, w, h, image::imageops::FilterType::CatmullRom);
    // The colours are already multiplied by how solid they are, and sharpening may push one past that.
    for p in small.pixels_mut() {
        let most = p.0[3];
        p.0[..3].iter_mut().for_each(|c| *c = (*c).min(most));
    }
    Some(SharedPixelBuffer::clone_from_slice(small.as_raw(), w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_a_large_picture_counts() {
        // One white line in eight: skipping pixels would show it as all white or all black.
        let mut big = SharedPixelBuffer::<Rgba8Pixel>::new(256, 256);
        for (i, p) in big.make_mut_slice().iter_mut().enumerate() {
            let c = if i % 8 == 0 { 255 } else { 0 };
            *p = Rgba8Pixel { r: c, g: c, b: c, a: 255 };
        }
        let small = shrink(&big, 1.0 / 8.0).unwrap();
        assert_eq!((small.width(), small.height()), (32, 32));
        assert!(small.as_slice()[33 * 15].r.abs_diff(32) < 12, "{:?}", small.as_slice()[33 * 15]);
        assert!(shrink(&big, 1.0).is_none());
    }
}
