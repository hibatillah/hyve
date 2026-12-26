use serde::{Deserialize, Serialize};

use crate::{PaletteColor, Timestamp};

macro_rules! identifier {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(pub i64);
    };
}

identifier!(ItemId);
identifier!(FolderId);
identifier!(TagId);

/// Media formats Hyve accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Png,
    Jpeg,
    Webp,
    Gif,
    Svg,
    Avif,
    Mp4,
}

impl MediaKind {
    pub const ALL: [MediaKind; 7] = [
        MediaKind::Png,
        MediaKind::Jpeg,
        MediaKind::Webp,
        MediaKind::Gif,
        MediaKind::Svg,
        MediaKind::Avif,
        MediaKind::Mp4,
    ];

    pub fn from_extension(extension: &str) -> Option<Self> {
        Some(match extension.to_ascii_lowercase().as_str() {
            "png" => Self::Png,
            "jpg" | "jpeg" => Self::Jpeg,
            "webp" => Self::Webp,
            "gif" => Self::Gif,
            "svg" => Self::Svg,
            "avif" => Self::Avif,
            "mp4" | "m4v" => Self::Mp4,
            _ => return None,
        })
    }

    pub fn from_mime(mime: &str) -> Option<Self> {
        let essence = mime.split(';').next().unwrap_or_default().trim();
        Self::ALL.into_iter().find(|kind| kind.mime() == essence)
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Gif => "gif",
            Self::Svg => "svg",
            Self::Avif => "avif",
            Self::Mp4 => "mp4",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Gif => "image/gif",
            Self::Svg => "image/svg+xml",
            Self::Avif => "image/avif",
            Self::Mp4 => "video/mp4",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPG",
            Self::Webp => "WebP",
            Self::Gif => "GIF",
            Self::Svg => "SVG",
            Self::Avif => "AVIF",
            Self::Mp4 => "MP4",
        }
    }

    pub fn is_video(self) -> bool {
        self == Self::Mp4
    }
}

/// How an item is shown: rotate first, then flip. The original file is never changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Orientation {
    /// Clockwise quarter turns, 0 to 3.
    pub quarter_turns: u8,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

impl Orientation {
    pub fn is_identity(self) -> bool {
        self == Self::default()
    }

    /// Turns the picture as currently shown, clockwise for a positive step.
    pub fn rotated(mut self, steps: i8) -> Self {
        // A turn applied after one mirror equals the opposite turn applied before it.
        let mirrored = self.flip_horizontal != self.flip_vertical;
        let steps = if mirrored { -steps } else { steps };
        self.quarter_turns = (self.quarter_turns as i8 + steps).rem_euclid(4) as u8;
        self
    }

    pub fn flipped_horizontally(mut self) -> Self {
        self.flip_horizontal = !self.flip_horizontal;
        self
    }

    pub fn flipped_vertically(mut self) -> Self {
        self.flip_vertical = !self.flip_vertical;
        self
    }

    pub fn swaps_sides(self) -> bool {
        self.quarter_turns % 2 == 1
    }
}

/// Where a saved social media post came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourcePost {
    pub platform: String,
    pub account: String,
    pub caption: String,
    pub posted_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub name: String,
    pub note: String,
    pub link: String,
    pub kind: MediaKind,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub duration_millis: Option<u64>,
    pub orientation: Orientation,
    pub content_hash: String,
    pub date_taken: Option<Timestamp>,
    pub added_at: Timestamp,
    pub modified_at: Timestamp,
    pub opened_at: Option<Timestamp>,
    /// Stars given by the user, 0 to 5; 0 means not rated.
    #[serde(default)]
    pub rating: u8,
    pub deleted_at: Option<Timestamp>,
    pub folder_ids: Vec<FolderId>,
    pub tag_ids: Vec<TagId>,
    pub colors: Vec<PaletteColor>,
    pub source_post: Option<SourcePost>,
}

impl Item {
    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// Width and height as shown, after rotation.
    pub fn displayed_size(&self) -> (u32, u32) {
        if self.orientation.swaps_sides() { (self.height, self.width) } else { (self.width, self.height) }
    }

    /// Displayed width divided by height; 1.0 for unknown sizes.
    pub fn aspect_ratio(&self) -> f32 {
        let (width, height) = self.displayed_size();
        if width == 0 || height == 0 { 1.0 } else { width as f32 / height as f32 }
    }

    /// Key of the original file in storage.
    pub fn storage_key(&self) -> String {
        format!("originals/{}.{}", self.content_hash, self.kind.extension())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub parent_id: Option<FolderId>,
    pub position: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub id: TagId,
    pub name: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_wraps_and_swaps_sides() {
        let turned = Orientation::default().rotated(1);
        assert_eq!(turned.quarter_turns, 1);
        assert!(turned.swaps_sides());
        assert_eq!(turned.rotated(-2).quarter_turns, 3);
        assert_eq!(Orientation::default().rotated(-1).quarter_turns, 3);
    }

    #[test]
    fn rotating_a_mirrored_picture_still_turns_clockwise_on_screen() {
        let mirrored = Orientation::default().flipped_horizontally();
        assert_eq!(mirrored.rotated(1).quarter_turns, 3);
    }

    #[test]
    fn extensions_are_case_insensitive_and_unknown_ones_are_rejected() {
        assert_eq!(MediaKind::from_extension("JPEG"), Some(MediaKind::Jpeg));
        assert_eq!(MediaKind::from_extension("psd"), None);
        assert_eq!(MediaKind::from_mime("video/mp4; codecs=avc1"), Some(MediaKind::Mp4));
    }
}
