//! Every user choice, stored as one JSON document.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Sort, View};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Grid,
    #[default]
    Masonry,
    List,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageFit {
    #[default]
    Fill,
    Fit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    Blue,
    Violet,
    Pink,
    Red,
    Orange,
    Green,
    Teal,
    Gray,
}

impl Accent {
    pub const ALL: [Accent; 8] = [
        Accent::Blue,
        Accent::Violet,
        Accent::Pink,
        Accent::Red,
        Accent::Orange,
        Accent::Green,
        Accent::Teal,
        Accent::Gray,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Corners {
    #[default]
    Rounded,
    Subtle,
    Square,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoubleClick {
    #[default]
    Preview,
    DefaultApp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemInfo {
    pub name: bool,
    pub tags: bool,
    pub colors: bool,
    pub format_badge: bool,
    pub rating: bool,
}

impl Default for ItemInfo {
    fn default() -> Self {
        Self { name: true, tags: false, colors: false, format_badge: true, rating: false }
    }
}

pub const INTERFACE_SIZES: [(&str, u16); 5] = [("90%", 90), ("100%", 100), ("110%", 110), ("125%", 125), ("150%", 150)];

pub const LEFT_SIDEBAR_DEFAULT: f32 = 260.0;
pub const LEFT_SIDEBAR_MINIMUM: f32 = 260.0;
pub const LEFT_SIDEBAR_MAXIMUM: f32 = 288.0;
pub const RIGHT_SIDEBAR_DEFAULT: f32 = 280.0;
pub const RIGHT_SIDEBAR_MINIMUM: f32 = 260.0;
pub const RIGHT_SIDEBAR_MAXIMUM: f32 = 396.0;
/// The right sidebar closes itself when the gallery would get narrower than this.
pub const GALLERY_MINIMUM: f32 = 360.0;

/// Tile size bounds of the View menu slider, in logical pixels.
pub const SIZE_MINIMUM: f32 = 96.0;
pub const SIZE_MAXIMUM: f32 = 480.0;
pub const SIZE_DEFAULT: f32 = 220.0;
pub const SIZE_STEP: f32 = 32.0;
pub const SPACING_MAXIMUM: f32 = 32.0;
pub const SPACING_DEFAULT: f32 = 10.0;
pub const CACHE_LIMIT_MINIMUM_MEGABYTES: u64 = 256;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub double_click: DoubleClick,
    pub open_at_login: bool,
    pub close_to_tray: bool,

    pub theme: ThemeChoice,
    pub accent: Accent,
    pub corners: Corners,
    /// How large the whole interface is drawn, in percent.
    pub interface_size: u16,
    pub translucent: bool,
    pub animation: bool,

    pub view_mode: ViewMode,
    pub size: f32,
    pub spacing: f32,
    pub image_fit: ImageFit,
    pub item_info: ItemInfo,
    pub autoplay_video: bool,
    pub include_subfolders: bool,
    pub sort: Sort,

    pub left_sidebar_width: f32,
    pub right_sidebar_width: f32,
    pub left_sidebar_visible: bool,
    pub right_sidebar_visible: bool,
    pub last_view: View,
    pub video_volume: f32,
    pub video_muted: bool,

    pub cache_limit_megabytes: u64,

    /// Action id to keystroke, only for changed ones. An empty string means unbound.
    pub shortcuts: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            double_click: DoubleClick::default(),
            open_at_login: false,
            close_to_tray: false,
            theme: ThemeChoice::default(),
            accent: Accent::default(),
            corners: Corners::default(),
            interface_size: 100,
            translucent: true,
            animation: true,
            view_mode: ViewMode::default(),
            size: SIZE_DEFAULT,
            spacing: SPACING_DEFAULT,
            image_fit: ImageFit::default(),
            item_info: ItemInfo::default(),
            autoplay_video: true,
            include_subfolders: true,
            sort: Sort::default(),
            left_sidebar_width: LEFT_SIDEBAR_DEFAULT,
            right_sidebar_width: RIGHT_SIDEBAR_DEFAULT,
            left_sidebar_visible: true,
            right_sidebar_visible: true,
            last_view: View::All,
            video_volume: 0.8,
            video_muted: false,
            cache_limit_megabytes: 2048,
            shortcuts: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Pulls stored numbers back into their allowed ranges.
    pub fn sanitized(mut self) -> Self {
        let clamp = |value: f32, minimum: f32, maximum: f32, fallback: f32| {
            if value.is_finite() { value.clamp(minimum, maximum) } else { fallback }
        };
        self.size = clamp(self.size, SIZE_MINIMUM, SIZE_MAXIMUM, SIZE_DEFAULT);
        self.spacing = clamp(self.spacing, 0.0, SPACING_MAXIMUM, SPACING_DEFAULT);
        self.left_sidebar_width =
            clamp(self.left_sidebar_width, LEFT_SIDEBAR_MINIMUM, LEFT_SIDEBAR_MAXIMUM, LEFT_SIDEBAR_DEFAULT);
        self.right_sidebar_width =
            clamp(self.right_sidebar_width, RIGHT_SIDEBAR_MINIMUM, RIGHT_SIDEBAR_MAXIMUM, RIGHT_SIDEBAR_DEFAULT);
        self.video_volume = clamp(self.video_volume, 0.0, 1.0, 0.8);
        self.cache_limit_megabytes = self.cache_limit_megabytes.max(CACHE_LIMIT_MINIMUM_MEGABYTES);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_and_missing_fields_fall_back_to_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"size": 9000, "future": 1}"#).unwrap();
        assert_eq!(settings.clone().sanitized().size, SIZE_MAXIMUM);
        assert!(settings.translucent);
    }
}
