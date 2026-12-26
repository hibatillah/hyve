//! Still and animated images.

use std::{
    fs::File,
    io::{BufReader, Cursor},
    path::Path,
    sync::OnceLock,
};

use anyhow::{Context, Result, bail};
use hyve_core::{MediaKind, Timestamp};
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageReader};
use resvg::{tiny_skia, usvg};

use crate::Picture;

pub(crate) struct Decoded {
    /// Size of the original, after its own EXIF orientation.
    pub width: u32,
    pub height: u32,
    pub picture: Picture,
}

/// One frame of an animation.
pub struct Frame {
    pub picture: Picture,
    pub delay_millis: u32,
}

/// Decoded frames of one animation are kept under this many bytes.
const ANIMATION_BUDGET_BYTES: usize = 192 * 1024 * 1024;

pub(crate) fn decode(path: &Path, kind: MediaKind, longest_side: u32) -> Result<Decoded> {
    match kind {
        MediaKind::Svg => svg(path, longest_side),
        MediaKind::Avif => {
            let picture = avif(path)?;
            Ok(Decoded { width: picture.width, height: picture.height, picture: picture.fitted(longest_side) })
        }
        MediaKind::Mp4 => bail!("not an image"),
        _ => {
            let image = raster(path)?;
            let (width, height) = (image.width(), image.height());
            let buffer = image.into_rgba8();
            let picture = Picture { width, height, rgba: buffer.into_raw() };
            Ok(Decoded { width, height, picture: picture.fitted(longest_side) })
        }
    }
}

/// PNG, JPEG, GIF (first frame), and WebP, turned as their EXIF says.
pub(crate) fn raster(path: &Path) -> Result<DynamicImage> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(768 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder)?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

fn avif(path: &Path) -> Result<Picture> {
    use avif_decode::Image;

    let bytes = std::fs::read(path)?;
    let image = avif_decode::Decoder::from_avif(&bytes)
        .map_err(|error| anyhow::anyhow!("AVIF: {error}"))?
        .to_image()
        .map_err(|error| anyhow::anyhow!("AVIF: {error}"))?;
    let narrow = |value: u16| (value >> 8) as u8;
    let (width, height, rgba): (usize, usize, Vec<u8>) = match image {
        Image::Rgb8(image) => {
            (image.width(), image.height(), image.pixels().flat_map(|p| [p.r, p.g, p.b, 255]).collect())
        }
        Image::Rgb16(image) => (
            image.width(),
            image.height(),
            image.pixels().flat_map(|p| [narrow(p.r), narrow(p.g), narrow(p.b), 255]).collect(),
        ),
        Image::Rgba8(image) => {
            (image.width(), image.height(), image.pixels().flat_map(|p| [p.r, p.g, p.b, p.a]).collect())
        }
        Image::Rgba16(image) => (
            image.width(),
            image.height(),
            image.pixels().flat_map(|p| [narrow(p.r), narrow(p.g), narrow(p.b), narrow(p.a)]).collect(),
        ),
        Image::Gray8(image) => (
            image.width(),
            image.height(),
            image.pixels().flat_map(|p| [p.value(), p.value(), p.value(), 255]).collect(),
        ),
        Image::Gray16(image) => (
            image.width(),
            image.height(),
            image.pixels().flat_map(|p| [narrow(p.value()), narrow(p.value()), narrow(p.value()), 255]).collect(),
        ),
    };
    Ok(Picture { width: width as u32, height: height as u32, rgba })
}

/// System fonts are loaded once, and only when some SVG has text.
fn fonts() -> &'static usvg::FontdbResolver {
    static FONTS: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    FONTS.get_or_init(usvg::FontdbResolver::system)
}

fn svg(path: &Path, longest_side: u32) -> Result<Decoded> {
    let bytes = std::fs::read(path)?;
    let mut resolvers = usvg::Resolvers { font: fonts(), ..Default::default() };
    // An SVG must not pull other files from disk into its picture.
    resolvers.image_href.resolve_string = Box::new(|_, _, _| None);
    let tree =
        usvg::Tree::from_data(&bytes, &usvg::Options::default(), &resolvers).context("the SVG could not be parsed")?;
    let size = tree.size();
    let (width, height) = (size.width().round().max(1.0) as u32, size.height().round().max(1.0) as u32);
    // Vectors are drawn at the requested size, so small ones stay sharp.
    let target = if longest_side == 0 { width.max(height) } else { longest_side };
    let scale = target.min(8192) as f32 / size.width().max(size.height());
    let (pixel_width, pixel_height) =
        ((size.width() * scale).round().max(1.0) as u32, (size.height() * scale).round().max(1.0) as u32);
    let mut pixmap = tiny_skia::Pixmap::new(pixel_width, pixel_height).context("the SVG is too large")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    Ok(Decoded { width, height, picture: Picture { width: pixel_width, height: pixel_height, rgba } })
}

/// All frames of an animated GIF or WebP; an empty list means the file is not animated.
pub fn decode_frames(path: &Path, longest_side: u32) -> Result<Vec<Frame>> {
    let kind = crate::detect(path);
    let open = || -> Result<BufReader<File>> { Ok(BufReader::new(File::open(path)?)) };
    let frames = match kind {
        Some(MediaKind::Gif) => image::codecs::gif::GifDecoder::new(open()?)?.into_frames(),
        Some(MediaKind::Webp) => {
            let decoder = image::codecs::webp::WebPDecoder::new(Cursor::new(std::fs::read(path)?))?;
            if !decoder.has_animation() {
                return Ok(Vec::new());
            }
            decoder.into_frames()
        }
        _ => return Ok(Vec::new()),
    };
    let mut decoded = Vec::new();
    let mut used = 0;
    for frame in frames {
        let frame = frame?;
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let delay_millis = (numerator / denominator.max(1)).max(20);
        let buffer = frame.into_buffer();
        let picture = Picture { width: buffer.width(), height: buffer.height(), rgba: buffer.into_raw() };
        let picture = picture.fitted(longest_side);
        used += picture.rgba.len();
        if used > ANIMATION_BUDGET_BYTES {
            break;
        }
        decoded.push(Frame { picture, delay_millis });
    }
    if decoded.len() < 2 {
        decoded.clear();
    }
    Ok(decoded)
}

/// EXIF DateTimeOriginal, read as UTC because EXIF usually has no time zone.
pub(crate) fn date_taken(path: &Path) -> Option<Timestamp> {
    let mut reader = BufReader::new(File::open(path).ok()?);
    let exif = exif::Reader::new().read_from_container(&mut reader).ok()?;
    let field = exif.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)?;
    let exif::Value::Ascii(values) = &field.value else { return None };
    let taken = exif::DateTime::from_ascii(values.first()?).ok()?;
    let days = days_from_civil(taken.year as i64, taken.month as i64, taken.day as i64);
    let seconds = days * 86_400 + taken.hour as i64 * 3600 + taken.minute as i64 * 60 + taken.second as i64;
    Some(seconds * 1000)
}

/// Days since 1970-01-01 in the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_count_from_the_unix_epoch() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2026, 12, 26), 20_813);
    }
}
