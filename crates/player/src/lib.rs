//! Video playback on Media Foundation's media engine. Decodes on the GPU, plays sound itself,
//! and hands the screen one BGRA picture at a time. Plays local files and http(s) URLs.

#[cfg(windows)]
mod engine;

#[cfg(windows)]
pub use engine::Player;

/// One video picture in BGRA, fully opaque.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// The largest size with the video's proportions that fits the box, never larger than the video.
pub fn fit(video: (u32, u32), limit: (u32, u32)) -> (u32, u32) {
    let (width, height) = (video.0.max(1), video.1.max(1));
    let scale = (limit.0.max(1) as f64 / width as f64).min(limit.1.max(1) as f64 / height as f64).min(1.0);
    let side = |length: u32| ((length as f64 * scale).round() as u32).max(2);
    (side(width), side(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_fit_the_box_without_growing() {
        assert_eq!(fit((1920, 1080), (960, 960)), (960, 540));
        assert_eq!(fit((320, 180), (1000, 1000)), (320, 180));
        assert_eq!(fit((1080, 1920), (500, 500)), (281, 500));
    }
}
