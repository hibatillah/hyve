use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use hyve_core::{MediaKind, Orientation};
use image::{DynamicImage, ImageFormat, RgbaImage};

use crate::{Picture, still};

/// The picture as shown: rotated, then flipped.
pub fn orient(picture: &Picture, orientation: Orientation) -> Picture {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let (out_width, out_height) = if orientation.swaps_sides() { (height, width) } else { (width, height) };
    let mut rgba = vec![0; picture.rgba.len()];
    for y in 0..out_height {
        for x in 0..out_width {
            let shown_x = if orientation.flip_horizontal { out_width - 1 - x } else { x };
            let shown_y = if orientation.flip_vertical { out_height - 1 - y } else { y };
            let (source_x, source_y) = match orientation.quarter_turns % 4 {
                1 => (shown_y, height - 1 - shown_x),
                2 => (width - 1 - shown_x, height - 1 - shown_y),
                3 => (width - 1 - shown_y, shown_x),
                _ => (shown_x, shown_y),
            };
            let from = (source_y * width + source_x) * 4;
            let to = (y * out_width + x) * 4;
            rgba[to..to + 4].copy_from_slice(&picture.rgba[from..from + 4]);
        }
    }
    Picture { width: out_width as u32, height: out_height as u32, rgba }
}

/// Writes the file to `destination`, turned as shown. Returns the path written, which gets
/// a `.png` extension when the format cannot be re-encoded. A turned video is copied unturned.
pub fn export(source: &Path, destination: &Path, kind: MediaKind, orientation: Orientation) -> Result<PathBuf> {
    if orientation.is_identity() || matches!(kind, MediaKind::Mp4 | MediaKind::Gif) {
        std::fs::copy(source, destination).with_context(|| format!("cannot write {}", destination.display()))?;
        return Ok(destination.to_path_buf());
    }
    let (picture, format, destination) = match kind {
        MediaKind::Png => (full(source, kind)?, ImageFormat::Png, destination.to_path_buf()),
        MediaKind::Jpeg => (full(source, kind)?, ImageFormat::Jpeg, destination.to_path_buf()),
        MediaKind::Webp => (full(source, kind)?, ImageFormat::WebP, destination.to_path_buf()),
        _ => (full(source, kind)?, ImageFormat::Png, destination.with_extension("png")),
    };
    let turned = orient(&picture, orientation);
    let buffer = RgbaImage::from_raw(turned.width, turned.height, turned.rgba).context("bad picture size")?;
    let image = DynamicImage::ImageRgba8(buffer);
    let image = if format == ImageFormat::Jpeg { DynamicImage::ImageRgb8(image.to_rgb8()) } else { image };
    image.save_with_format(&destination, format).with_context(|| format!("cannot write {}", destination.display()))?;
    Ok(destination)
}

fn full(source: &Path, kind: MediaKind) -> Result<Picture> {
    Ok(still::decode(source, kind, 0)?.picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2×1 picture: A then B, told apart by their red channel.
    fn pair() -> Picture {
        Picture { width: 2, height: 1, rgba: vec![1, 0, 0, 255, 2, 0, 0, 255] }
    }

    fn reds(picture: &Picture) -> Vec<u8> {
        picture.rgba.as_chunks::<4>().0.iter().map(|pixel| pixel[0]).collect()
    }

    #[test]
    fn quarter_turns_go_clockwise() {
        let turned = orient(&pair(), Orientation::default().rotated(1));
        assert_eq!((turned.width, turned.height), (1, 2));
        assert_eq!(reds(&turned), [1, 2]);
        assert_eq!(reds(&orient(&pair(), Orientation::default().rotated(-1))), [2, 1]);
        assert_eq!(reds(&orient(&pair(), Orientation::default().rotated(2))), [2, 1]);
    }

    #[test]
    fn flips_apply_to_the_turned_picture() {
        let shown = Orientation::default().rotated(1).flipped_vertically();
        assert_eq!(reds(&orient(&pair(), shown)), [2, 1]);
        // Turning the mirrored picture clockwise on screen puts the left pixel on top.
        let mirrored_then_turned = Orientation::default().flipped_horizontally().rotated(1);
        assert_eq!(reds(&orient(&pair(), mirrored_then_turned)), [2, 1]);
    }
}
