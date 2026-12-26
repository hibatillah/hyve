//! Types and rules of Hyve. Pure Rust: no database, no file system, no GPUI.

pub mod color;
pub mod filename;
pub mod filter;
pub mod item;
pub mod library;
pub mod settings;
pub mod shortcuts;
pub mod sort;
pub mod view;

pub use color::{PaletteColor, Rgb};
pub use filter::{Filter, Presence, Range, Shape};
pub use item::{Folder, FolderId, Item, ItemId, MediaKind, Orientation, SourcePost, Tag, TagId};
pub use library::{Library, Query};
pub use settings::Settings;
pub use sort::{Sort, SortKey};
pub use view::{Destination, DropRejected, View};

/// Days an item stays in Trash before it is deleted for good.
pub const TRASH_RETENTION_DAYS: i64 = 30;

/// Milliseconds since the Unix epoch.
pub type Timestamp = i64;

pub const DAY_MILLIS: Timestamp = 86_400_000;

pub fn now_millis() -> Timestamp {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as Timestamp)
}
