//! Reading media files: kind, size, pixels, palette, metadata, content hash, and export.

mod export;
mod palette;
mod sample;
mod still;
#[cfg(windows)]
mod video;

use std::{fs::File, io::Read, path::Path};

use anyhow::{Context, Result, bail};
use hyve_core::{MediaKind, Timestamp};

pub use export::{export, orient};
pub use palette::palette;
pub use sample::write_sample;
pub use still::{Frame, decode_frames};

/// Pixels in straight (not premultiplied) RGBA.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn has_transparency(&self) -> bool {
        self.rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] < 255)
    }

    /// Scales down so the longest side is at most `longest_side`; never scales up.
    pub fn fitted(self, longest_side: u32) -> Picture {
        let longest = self.width.max(self.height);
        if longest <= longest_side || longest_side == 0 {
            return self;
        }
        let scale = |side: u32| ((side as u64 * longest_side as u64) / longest as u64).max(1) as u32;
        let (width, height) = (scale(self.width), scale(self.height));
        match image::RgbaImage::from_raw(self.width, self.height, self.rgba) {
            Some(buffer) => {
                let resized = image::imageops::thumbnail(&buffer, width, height);
                Picture { width, height, rgba: resized.into_raw() }
            }
            None => Picture { width: 0, height: 0, rgba: Vec::new() },
        }
    }

    /// PNG when some pixel is see-through, otherwise JPEG.
    pub fn encode_compact(&self) -> Result<Vec<u8>> {
        let buffer = image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
            .context("the picture has the wrong number of pixels")?;
        let mut bytes = std::io::Cursor::new(Vec::new());
        if self.has_transparency() {
            buffer.write_to(&mut bytes, image::ImageFormat::Png)?;
        } else {
            let opaque = image::DynamicImage::ImageRgba8(buffer).to_rgb8();
            opaque.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 86))?;
        }
        Ok(bytes.into_inner())
    }

    /// Reads back a picture written by `encode_compact`.
    pub fn decode_compact(bytes: &[u8]) -> Result<Picture> {
        let buffer = image::load_from_memory(bytes)?.to_rgba8();
        Ok(Picture { width: buffer.width(), height: buffer.height(), rgba: buffer.into_raw() })
    }
}

/// What is known about a file without keeping its pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub kind: MediaKind,
    pub width: u32,
    pub height: u32,
    pub duration_millis: Option<u64>,
    pub date_taken: Option<Timestamp>,
}

/// A probe plus a downscaled picture, read in one pass.
pub struct Inspection {
    pub probe: Probe,
    pub picture: Picture,
}

/// Largest file Hyve reads into memory to decode it.
const MAXIMUM_IMAGE_BYTES: u64 = 512 * 1024 * 1024;

/// The kind from the file's first bytes, falling back to its extension for text formats.
pub fn detect(path: &Path) -> Option<MediaKind> {
    let mut head = [0u8; 512];
    let length = File::open(path).ok()?.read(&mut head).ok()?;
    let head = &head[..length];
    let by_content = if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(MediaKind::Png)
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(MediaKind::Jpeg)
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some(MediaKind::Gif)
    } else if head.len() >= 12 && head.starts_with(b"RIFF") && &head[8..12] == b"WEBP" {
        Some(MediaKind::Webp)
    } else if head.len() >= 12 && &head[4..8] == b"ftyp" {
        // HEIF and AVIF share the container with MP4; the brand list tells them apart.
        let box_length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        let brands = &head[8..box_length.clamp(12, head.len())];
        let has = |brand: &[u8]| brands.as_chunks::<4>().0.iter().any(|chunk| chunk == brand);
        if has(b"avif") || has(b"avis") {
            Some(MediaKind::Avif)
        } else if has(b"heic") || has(b"heix") || has(b"mif1") || &head[8..12] == b"qt  " {
            None
        } else {
            Some(MediaKind::Mp4)
        }
    } else {
        None
    };
    by_content.or_else(|| {
        let text = String::from_utf8_lossy(head);
        let extension = path.extension()?.to_str()?;
        (extension.eq_ignore_ascii_case("svg") && text.trim_start_matches('\u{feff}').trim_start().starts_with('<'))
            .then_some(MediaKind::Svg)
    })
}

/// Reads size, duration, date taken, and a picture no larger than `longest_side`.
pub fn inspect(path: &Path, longest_side: u32) -> Result<Inspection> {
    let kind = detect(path).with_context(|| format!("{} is not a supported format", display_name(path)))?;
    if kind.is_video() {
        #[cfg(windows)]
        {
            let video = video::read(path)?;
            let probe = Probe {
                kind,
                width: video.picture.width,
                height: video.picture.height,
                duration_millis: Some(video.duration_millis),
                date_taken: None,
            };
            return Ok(Inspection { probe, picture: video.picture.fitted(longest_side) });
        }
        #[cfg(not(windows))]
        bail!("video is only supported on Windows");
    }
    if std::fs::metadata(path)?.len() > MAXIMUM_IMAGE_BYTES {
        bail!("{} is too large", display_name(path));
    }
    let decoded =
        still::decode(path, kind, longest_side).with_context(|| format!("{} could not be read", display_name(path)))?;
    let probe = Probe {
        kind,
        width: decoded.width,
        height: decoded.height,
        duration_millis: None,
        date_taken: still::date_taken(path),
    };
    Ok(Inspection { probe, picture: decoded.picture })
}

/// A picture of the file no larger than `longest_side` (0 keeps the full size).
pub fn decode(path: &Path, longest_side: u32) -> Result<Picture> {
    Ok(inspect(path, longest_side)?.picture)
}

/// BLAKE3 of the whole file, in hex.
pub fn hash_file(path: &Path) -> Result<String> {
    let mut hasher = blake3::Hasher::new();
    let file = File::open(path).with_context(|| format!("cannot open {}", display_name(path)))?;
    hasher.update_reader(file)?;
    Ok(hasher.finalize().to_hex().to_string())
}

fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}
