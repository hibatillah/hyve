use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb(pub u8, pub u8, pub u8);

/// A palette color and the share of the picture it covers (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaletteColor {
    pub rgb: Rgb,
    pub share: f32,
}

/// CIE76 distance under which two colors count as the same for the color filter.
pub const SIMILAR_DISTANCE: f32 = 22.0;

/// Palette entries smaller than this are ignored by the color filter.
pub const MINIMUM_SHARE: f32 = 0.04;

impl Rgb {
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.trim().trim_start_matches('#');
        if digits.len() != 6 || !digits.is_ascii() {
            return None;
        }
        let channel = |start: usize| u8::from_str_radix(&digits[start..start + 2], 16).ok();
        Some(Self(channel(0)?, channel(2)?, channel(4)?))
    }

    pub fn to_u32(self) -> u32 {
        (self.0 as u32) << 16 | (self.1 as u32) << 8 | self.2 as u32
    }

    /// CIE L*a*b* under D65.
    pub fn to_lab(self) -> [f32; 3] {
        fn linear(channel: u8) -> f32 {
            let value = channel as f32 / 255.0;
            if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        }
        fn curve(value: f32) -> f32 {
            if value > 0.008856 { value.cbrt() } else { 7.787 * value + 16.0 / 116.0 }
        }
        let (red, green, blue) = (linear(self.0), linear(self.1), linear(self.2));
        let x = curve((0.4124 * red + 0.3576 * green + 0.1805 * blue) / 0.95047);
        let y = curve(0.2126 * red + 0.7152 * green + 0.0722 * blue);
        let z = curve((0.0193 * red + 0.1192 * green + 0.9505 * blue) / 1.08883);
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }

    pub fn distance(self, other: Rgb) -> f32 {
        let (first, second) = (self.to_lab(), other.to_lab());
        first.iter().zip(second).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt()
    }
}

pub fn palette_contains(palette: &[PaletteColor], wanted: Rgb) -> bool {
    palette.iter().any(|color| color.share >= MINIMUM_SHARE && color.rgb.distance(wanted) <= SIMILAR_DISTANCE)
}

/// How far two palettes are apart: 0 is identical, larger is less alike.
pub fn palette_distance(first: &[PaletteColor], second: &[PaletteColor]) -> f32 {
    if first.is_empty() || second.is_empty() {
        return f32::MAX;
    }
    let one_way = |from: &[PaletteColor], to: &[PaletteColor]| {
        let total: f32 = from.iter().map(|color| color.share).sum();
        let weighted: f32 = from
            .iter()
            .map(|color| {
                let nearest = to.iter().map(|other| color.rgb.distance(other.rgb)).fold(f32::MAX, f32::min);
                nearest * color.share
            })
            .sum();
        weighted / total.max(f32::EPSILON)
    };
    (one_way(first, second) + one_way(second, first)) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn color(red: u8, green: u8, blue: u8, share: f32) -> PaletteColor {
        PaletteColor { rgb: Rgb(red, green, blue), share }
    }

    #[test]
    fn hex_round_trips() {
        assert_eq!(Rgb::from_hex("#1A2b3C"), Some(Rgb(26, 43, 60)));
        assert_eq!(Rgb(26, 43, 60).to_hex(), "#1A2B3C");
        assert_eq!(Rgb::from_hex("#12345"), None);
    }

    #[test]
    fn similar_colors_match_and_different_ones_do_not() {
        let palette = [color(220, 40, 40, 0.6), color(10, 10, 10, 0.4)];
        assert!(palette_contains(&palette, Rgb(205, 50, 45)));
        assert!(!palette_contains(&palette, Rgb(40, 40, 220)));
    }

    #[test]
    fn tiny_palette_entries_are_ignored() {
        assert!(!palette_contains(&[color(255, 0, 0, 0.01)], Rgb(255, 0, 0)));
    }

    #[test]
    fn closer_palettes_have_smaller_distance() {
        let red = [color(200, 30, 30, 1.0)];
        let dark_red = [color(160, 20, 20, 1.0)];
        let blue = [color(30, 30, 200, 1.0)];
        assert!(palette_distance(&red, &dark_red) < palette_distance(&red, &blue));
        assert_eq!(palette_distance(&red, &red), 0.0);
        assert_eq!(palette_distance(&red, &[]), f32::MAX);
    }
}
