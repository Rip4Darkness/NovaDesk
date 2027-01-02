// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0

//! Added for Nova Desk: pictures at the exact size they are drawn at, so that scaling them doesn't skip pixels.

use alloc::vec::Vec;
use core::cell::RefCell;
use i_slint_core::graphics::{IntSize, Rgba8Pixel, SharedImageBuffer, SharedPixelBuffer};

/// Pictures that were resized lately. Each keeps its source, so the address of that stays its own.
const KEPT: usize = 64;

struct Resized {
    from: SharedImageBuffer,
    size: IntSize,
    to: SharedImageBuffer,
}

std::thread_local!(static RESIZED: RefCell<Vec<Resized>> = const { RefCell::new(Vec::new()) });

fn address(buffer: &SharedImageBuffer) -> *const u8 {
    match buffer {
        SharedImageBuffer::RGB8(b) => b.as_bytes().as_ptr(),
        SharedImageBuffer::RGBA8(b) | SharedImageBuffer::RGBA8Premultiplied(b) => b.as_bytes().as_ptr(),
        _ => core::ptr::null(),
    }
}

pub(super) fn resized(from: SharedImageBuffer, size: IntSize) -> SharedImageBuffer {
    let was = from.size();
    if was == size || was.is_empty() || size.is_empty() || address(&from).is_null() {
        return from;
    }
    RESIZED.with_borrow_mut(|kept| {
        if let Some(i) = kept.iter().position(|k| k.size == size && address(&k.from) == address(&from) && k.from.size() == was) {
            let found = kept.remove(i);
            let to = found.to.clone();
            kept.push(found);
            return to;
        }
        let to = resize(&from, size);
        if kept.len() == KEPT {
            kept.remove(0);
        }
        kept.push(Resized { from, size, to: to.clone() });
        to
    })
}

/// For every new pixel: the first old one that counts, and how much it and the ones after it do.
fn shares(old: u32, new: u32) -> Vec<(usize, Vec<f32>)> {
    let step = old as f32 / new as f32;
    let reach = step.max(1.);
    (0..new)
        .map(|i| {
            let middle = (i as f32 + 0.5) * step;
            let first = (middle - reach).floor().max(0.) as usize;
            let end = ((middle + reach).ceil() as usize).min(old as usize);
            let mut all: Vec<f32> = (first..end).map(|p| (1. - (p as f32 + 0.5 - middle).abs() / reach).max(0.)).collect();
            let sum: f32 = all.iter().sum();
            all.iter_mut().for_each(|s| *s /= sum);
            (first, all)
        })
        .collect()
}

fn resize(from: &SharedImageBuffer, size: IntSize) -> SharedImageBuffer {
    let (w, h) = (from.width() as usize, from.height() as usize);
    // Multiplied by how solid they are, or see-through pixels would colour the edges.
    let pixels: Vec<[f32; 4]> = match from {
        SharedImageBuffer::RGB8(b) => b.as_slice().iter().map(|p| [p.r as f32, p.g as f32, p.b as f32, 255.]).collect(),
        SharedImageBuffer::RGBA8(b) => b
            .as_slice()
            .iter()
            .map(|p| {
                let a = p.a as f32 / 255.;
                [p.r as f32 * a, p.g as f32 * a, p.b as f32 * a, p.a as f32]
            })
            .collect(),
        SharedImageBuffer::RGBA8Premultiplied(b) => {
            b.as_slice().iter().map(|p| [p.r as f32, p.g as f32, p.b as f32, p.a as f32]).collect()
        }
        _ => return from.clone(),
    };
    let sum = |parts: &[f32], at: &dyn Fn(usize) -> [f32; 4]| {
        parts.iter().enumerate().fold([0f32; 4], |mut all, (k, part)| {
            all.iter_mut().zip(at(k)).for_each(|(a, c)| *a += c * part);
            all
        })
    };
    let (across, down) = (shares(w as u32, size.width), shares(h as u32, size.height));
    let mut rows = Vec::with_capacity(size.width as usize * h);
    for row in pixels.chunks_exact(w) {
        rows.extend(across.iter().map(|(first, parts)| sum(parts, &|k| row[first + k])));
    }
    let mut to = SharedPixelBuffer::<Rgba8Pixel>::new(size.width, size.height);
    let line = size.width as usize;
    for (y, out) in to.make_mut_slice().chunks_exact_mut(line).enumerate() {
        let (first, parts) = &down[y];
        for (x, p) in out.iter_mut().enumerate() {
            let [r, g, b, a] = sum(parts, &|k| rows[(first + k) * line + x]).map(|c| (c + 0.5) as u8);
            *p = Rgba8Pixel { r: r.min(a), g: g.min(a), b: b.min(a), a };
        }
    }
    SharedImageBuffer::RGBA8Premultiplied(to)
}

#[test]
fn every_line_counts_and_edges_keep_their_colour() {
    // One white line in eight, and a see-through half with a colour that must not leak.
    let mut big = SharedPixelBuffer::<Rgba8Pixel>::new(64, 64);
    for (i, p) in big.make_mut_slice().iter_mut().enumerate() {
        *p = match (i % 64 < 32, i % 8 == 0) {
            (true, white) => Rgba8Pixel { r: 255 * white as u8, g: 0, b: 0, a: 255 },
            _ => Rgba8Pixel { r: 0, g: 255, b: 0, a: 0 },
        };
    }
    let from = SharedImageBuffer::RGBA8(big);
    let SharedImageBuffer::RGBA8Premultiplied(small) = resized(from.clone(), IntSize::new(8, 8)) else { panic!() };
    assert!(small.as_slice()[9].r.abs_diff(32) < 8, "{:?}", small.as_slice()[9]);
    assert!(small.as_slice().iter().all(|p| p.g == 0));
    // The same one again isn't made twice.
    let again = resized(from.clone(), IntSize::new(8, 8));
    assert_eq!(address(&again), small.as_bytes().as_ptr());
    assert_eq!(address(&resized(from.clone(), IntSize::new(64, 64))), address(&from));
}
