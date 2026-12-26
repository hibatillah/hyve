use std::path::{Path, PathBuf};

use hyve_core::{MediaKind, Orientation};
use hyve_media::{Picture, decode_frames, detect, export, hash_file, inspect, palette};
use image::{Delay, Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};

fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("hyve-media-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn solid(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(color))
}

#[test]
fn every_still_format_is_detected_sized_and_scaled() {
    let directory = scratch("still");
    let red = solid(600, 400, [200, 40, 40, 255]);
    for (name, kind) in [("a.png", MediaKind::Png), ("a.webp", MediaKind::Webp), ("a.gif", MediaKind::Gif)] {
        let path = directory.join(name);
        red.save(&path).unwrap();
        let inspection = inspect(&path, 150).unwrap();
        assert_eq!(inspection.probe.kind, kind, "{name}");
        assert_eq!((inspection.probe.width, inspection.probe.height), (600, 400), "{name}");
        assert_eq!((inspection.picture.width, inspection.picture.height), (150, 100), "{name}");
    }
    let jpeg = directory.join("a.jpg");
    image::DynamicImage::ImageRgba8(red).to_rgb8().save(&jpeg).unwrap();
    assert_eq!(detect(&jpeg), Some(MediaKind::Jpeg));
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_kind_comes_from_content_not_from_the_name() {
    let directory = scratch("content");
    let disguised = directory.join("really-a-png.jpg");
    solid(4, 4, [1, 2, 3, 255]).save_with_format(&disguised, image::ImageFormat::Png).unwrap();
    assert_eq!(detect(&disguised), Some(MediaKind::Png));
    let text = directory.join("notes.png");
    std::fs::write(&text, "not a picture").unwrap();
    assert_eq!(detect(&text), None);
    assert!(inspect(&text, 100).err().unwrap().to_string().contains("notes.png"));
    let broken = directory.join("broken.png");
    std::fs::write(&broken, b"\x89PNG\r\n\x1a\nbroken").unwrap();
    assert!(inspect(&broken, 100).is_err());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn svg_is_drawn_at_the_requested_size_and_cannot_read_other_files() {
    let directory = scratch("svg");
    let secret = directory.join("secret.png");
    solid(10, 10, [0, 255, 0, 255]).save(&secret).unwrap();
    let path = directory.join("a.svg");
    std::fs::write(
        &path,
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
            <rect width="20" height="20" fill="#c82828"/>
            <image href="{}" x="20" width="20" height="20"/></svg>"##,
            secret.display()
        ),
    )
    .unwrap();
    let inspection = inspect(&path, 400).unwrap();
    assert_eq!((inspection.probe.width, inspection.probe.height), (40, 20));
    assert_eq!((inspection.picture.width, inspection.picture.height), (400, 200));
    let colors = palette(&inspection.picture);
    assert_eq!(colors.len(), 1, "the linked file must not be drawn: {colors:?}");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn avif_is_decoded() {
    let inspection = inspect(&fixture("red.avif"), 0).unwrap();
    assert_eq!(inspection.probe.kind, MediaKind::Avif);
    assert_eq!((inspection.probe.width, inspection.probe.height), (64, 48));
    let color = palette(&inspection.picture)[0].rgb;
    assert!(color.distance(hyve_core::Rgb(200, 40, 40)) < 12.0, "{color:?}");
}

#[test]
fn video_gives_duration_size_and_a_frame() {
    let inspection = inspect(&fixture("clip.mp4"), 160).unwrap();
    assert_eq!(inspection.probe.kind, MediaKind::Mp4);
    assert_eq!((inspection.probe.width, inspection.probe.height), (320, 180));
    assert!((1900..=2100).contains(&inspection.probe.duration_millis.unwrap()));
    assert_eq!((inspection.picture.width, inspection.picture.height), (160, 90));
    assert!(palette(&inspection.picture).len() > 2, "the test pattern has several colors");
}

#[test]
fn gif_animation_frames_and_delays_are_read() {
    let directory = scratch("gif");
    let path = directory.join("a.gif");
    let mut encoder = GifEncoder::new(std::fs::File::create(&path).unwrap());
    for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
        let frame = Frame::from_parts(solid(8, 8, color), 0, 0, Delay::from_numer_denom_ms(100, 1));
        encoder.encode_frame(frame).unwrap();
    }
    drop(encoder);
    let frames = decode_frames(&path, 4).unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].delay_millis, 100);
    assert_eq!(frames[0].picture.width, 4);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn compact_encoding_keeps_transparency_and_hash_follows_content() {
    let directory = scratch("compact");
    let see_through = Picture { width: 2, height: 2, rgba: [[10, 20, 30, 0]; 4].concat() };
    let back = Picture::decode_compact(&see_through.encode_compact().unwrap()).unwrap();
    assert!(back.has_transparency());
    let (first, second) = (directory.join("1"), directory.join("2"));
    std::fs::write(&first, "same").unwrap();
    std::fs::write(&second, "same").unwrap();
    assert_eq!(hash_file(&first).unwrap(), hash_file(&second).unwrap());
    std::fs::write(&second, "other").unwrap();
    assert_ne!(hash_file(&first).unwrap(), hash_file(&second).unwrap());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn export_turns_the_copy_and_leaves_the_original() {
    let directory = scratch("export");
    let source = directory.join("a.png");
    solid(30, 10, [5, 5, 5, 255]).save(&source).unwrap();
    let before = std::fs::read(&source).unwrap();
    let written =
        export(&source, &directory.join("out.png"), MediaKind::Png, Orientation::default().rotated(1)).unwrap();
    let turned = inspect(&written, 0).unwrap().probe;
    assert_eq!((turned.width, turned.height), (10, 30));
    assert_eq!(std::fs::read(&source).unwrap(), before);
    std::fs::remove_dir_all(directory).unwrap();
}
