use serde::{Deserialize, Serialize};

use crate::{FolderId, Item, MediaKind, Rgb, TagId, Timestamp, color};

/// An inclusive range with optional ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub minimum: Option<i64>,
    pub maximum: Option<i64>,
}

impl Range {
    pub const fn at_least(minimum: i64) -> Self {
        Self { minimum: Some(minimum), maximum: None }
    }

    pub const fn below(maximum: i64) -> Self {
        Self { minimum: None, maximum: Some(maximum - 1) }
    }

    pub const fn between(minimum: i64, maximum: i64) -> Self {
        Self { minimum: Some(minimum), maximum: Some(maximum) }
    }

    pub fn contains(self, value: i64) -> bool {
        self.minimum.is_none_or(|minimum| value >= minimum) && self.maximum.is_none_or(|maximum| value <= maximum)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shape {
    Landscape,
    Portrait,
    Square,
}

impl Shape {
    pub const ALL: [Shape; 3] = [Shape::Landscape, Shape::Portrait, Shape::Square];

    pub fn of(item: &Item) -> Self {
        let ratio = item.aspect_ratio();
        if ratio > 1.05 {
            Shape::Landscape
        } else if ratio < 0.95 {
            Shape::Portrait
        } else {
            Shape::Square
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Shape::Landscape => "Landscape",
            Shape::Portrait => "Portrait",
            Shape::Square => "Square",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Presence {
    Has,
    Missing,
}

impl Presence {
    fn matches(self, text: &str) -> bool {
        (self == Presence::Has) != text.trim().is_empty()
    }
}

/// The filter bar. Values inside one filter are alternatives; filters combine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    pub colors: Vec<Rgb>,
    pub tag_ids: Vec<TagId>,
    pub folder_ids: Vec<FolderId>,
    pub formats: Vec<MediaKind>,
    pub shapes: Vec<Shape>,
    /// Star counts to keep; 0 is "not rated".
    #[serde(default)]
    pub ratings: Vec<u8>,
    /// Longest side in pixels.
    pub dimensions: Option<Range>,
    /// Bytes.
    pub file_size: Option<Range>,
    pub date_added: Option<Range>,
    pub date_modified: Option<Range>,
    pub date_taken: Option<Range>,
    pub note: Option<Presence>,
    pub link: Option<Presence>,
}

impl Filter {
    pub fn is_empty(&self) -> bool {
        *self == Filter::default()
    }

    pub fn matches(&self, item: &Item) -> bool {
        let in_range = |range: &Option<Range>, value: Option<Timestamp>| {
            range.is_none_or(|range| value.is_some_and(|value| range.contains(value)))
        };
        (self.ratings.is_empty() || self.ratings.contains(&item.rating))
            && (self.colors.is_empty()
                || self.colors.iter().any(|wanted| color::palette_contains(&item.colors, *wanted)))
            && (self.tag_ids.is_empty() || self.tag_ids.iter().any(|id| item.tag_ids.contains(id)))
            && (self.folder_ids.is_empty() || self.folder_ids.iter().any(|id| item.folder_ids.contains(id)))
            && (self.formats.is_empty() || self.formats.contains(&item.kind))
            && (self.shapes.is_empty() || self.shapes.contains(&Shape::of(item)))
            && in_range(&self.dimensions, Some(item.width.max(item.height) as i64))
            && in_range(&self.file_size, Some(item.file_size as i64))
            && in_range(&self.date_added, Some(item.added_at))
            && in_range(&self.date_modified, Some(item.modified_at))
            && in_range(&self.date_taken, item.date_taken)
            && self.note.is_none_or(|presence| presence.matches(&item.note))
            && self.link.is_none_or(|presence| presence.matches(&item.link))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ItemId, PaletteColor, library::sample_item};

    #[test]
    fn filters_combine_and_values_are_alternatives() {
        let mut item = sample_item(ItemId(1), "a");
        item.tag_ids = vec![TagId(1)];
        item.colors = vec![PaletteColor { rgb: Rgb(250, 0, 0), share: 0.5 }];
        let mut filter =
            Filter { tag_ids: vec![TagId(1), TagId(2)], colors: vec![Rgb(250, 0, 0)], ..Default::default() };
        assert!(filter.matches(&item));
        filter.formats = vec![MediaKind::Mp4];
        assert!(!filter.matches(&item));
    }

    #[test]
    fn ranges_shape_and_presence() {
        let mut item = sample_item(ItemId(1), "a");
        item.width = 100;
        item.height = 200;
        let portrait =
            Filter { shapes: vec![Shape::Portrait], dimensions: Some(Range::at_least(200)), ..Default::default() };
        assert!(portrait.matches(&item));
        let noted = Filter { note: Some(Presence::Has), ..Default::default() };
        assert!(!noted.matches(&item));
        item.note = "hello".into();
        assert!(noted.matches(&item));
        let taken = Filter { date_taken: Some(Range::at_least(0)), ..Default::default() };
        assert!(!taken.matches(&item), "items without a date taken never match a date taken filter");
        assert!(Range::below(10).contains(9) && !Range::below(10).contains(10));
    }
}
