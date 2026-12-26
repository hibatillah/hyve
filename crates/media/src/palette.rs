use hyve_core::{PaletteColor, Rgb};

use crate::Picture;

const COLORS: usize = 5;
/// Colors closer than this (CIE76) are one palette entry.
const MERGE_DISTANCE: f32 = 18.0;
const SAMPLE_SIDE: u32 = 96;

#[derive(Clone, Copy, Default)]
struct Bucket {
    red: u64,
    green: u64,
    blue: u64,
    count: u64,
}

impl Bucket {
    fn add(&mut self, other: Bucket) {
        self.red += other.red;
        self.green += other.green;
        self.blue += other.blue;
        self.count += other.count;
    }

    fn color(self) -> Rgb {
        let average = |sum: u64| ((sum + self.count / 2) / self.count.max(1)) as u8;
        Rgb(average(self.red), average(self.green), average(self.blue))
    }
}

/// Up to five main colors, largest share first. See-through pixels do not count.
pub fn palette(picture: &Picture) -> Vec<PaletteColor> {
    let sample = picture.clone().fitted(SAMPLE_SIDE);
    let mut histogram = vec![Bucket::default(); 16 * 16 * 16];
    for pixel in sample.rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] >= 128) {
        let index = (pixel[0] as usize >> 4) << 8 | (pixel[1] as usize >> 4) << 4 | pixel[2] as usize >> 4;
        histogram[index].add(Bucket { red: pixel[0] as u64, green: pixel[1] as u64, blue: pixel[2] as u64, count: 1 });
    }
    let mut buckets: Vec<Bucket> = histogram.into_iter().filter(|bucket| bucket.count > 0).collect();
    buckets.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.color().0.cmp(&b.color().0)));
    let total: u64 = buckets.iter().map(|bucket| bucket.count).sum();

    let mut clusters: Vec<Bucket> = Vec::new();
    for bucket in buckets {
        let color = bucket.color();
        match clusters.iter_mut().find(|cluster| cluster.color().distance(color) < MERGE_DISTANCE) {
            Some(cluster) => cluster.add(bucket),
            None => clusters.push(bucket),
        }
    }
    clusters.sort_by_key(|cluster| std::cmp::Reverse(cluster.count));
    clusters
        .into_iter()
        .take(COLORS)
        .map(|cluster| PaletteColor { rgb: cluster.color(), share: cluster.count as f32 / total.max(1) as f32 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(pixels: &[[u8; 4]]) -> Picture {
        Picture { width: pixels.len() as u32, height: 1, rgba: pixels.concat() }
    }

    #[test]
    fn main_colors_come_with_their_share() {
        let mut pixels = vec![[220, 20, 20, 255]; 60];
        pixels.extend([[20, 20, 220, 255]; 30]);
        pixels.extend([[0, 255, 0, 0]; 6]);
        let colors = palette(&picture(&pixels));
        assert_eq!(colors.len(), 2);
        assert_eq!(colors[0].rgb, Rgb(220, 20, 20));
        assert!((colors[0].share - 2.0 / 3.0).abs() < 0.01);
    }

    #[test]
    fn a_fully_transparent_picture_has_no_colors() {
        assert!(palette(&picture(&[[0, 0, 0, 0]; 4])).is_empty());
    }
}
