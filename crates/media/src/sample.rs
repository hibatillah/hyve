//! Made-up pictures for demos, tests, and performance checks.

use std::path::Path;

use anyhow::Result;
use image::{Rgb, RgbImage};

/// Writes a PNG whose size and colors follow from `seed`, so it is the same every time.
pub fn write_sample(path: &Path, seed: u64, longest_side: u32) -> Result<()> {
    // A multiplicative hash spreads neighboring seeds apart.
    let mixed = seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let ratios = [(1, 1), (4, 3), (3, 4), (16, 9), (9, 16), (3, 2), (2, 3)];
    let (wide, tall) = ratios[(mixed >> 8) as usize % ratios.len()];
    let side = longest_side.max(16);
    let (width, height) = if wide >= tall { (side, side * tall / wide) } else { (side * wide / tall, side) };
    let channel = |shift: u32| 40 + ((mixed >> shift) % 190) as u32;
    let base = [channel(16), channel(24), channel(32)];
    let accent = [channel(40), channel(48), channel(56)];
    let circle = ((mixed >> 3) % width.max(1) as u64) as i64;
    let radius = (width.min(height) / 3) as i64;
    let picture = RgbImage::from_fn(width, height, |x, y| {
        let inside = (x as i64 - circle).pow(2) + (y as i64 - height as i64 / 2).pow(2) < radius * radius;
        let color = if inside { accent } else { base };
        let shade = y * 40 / height.max(1);
        // The top row carries the seed in the lowest bit, so no two samples are byte for byte equal.
        let bit = if y == 0 && x < 64 { ((seed >> x) & 1) as u8 } else { 0 };
        Rgb(color.map(|value| value.saturating_sub(shade) as u8 ^ bit))
    });
    picture.save_with_format(path, image::ImageFormat::Png)?;
    Ok(())
}
