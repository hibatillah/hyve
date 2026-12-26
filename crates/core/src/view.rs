use serde::{Deserialize, Serialize};

use crate::{FolderId, Item, TagId};

/// What the gallery is showing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum View {
    Inbox,
    #[default]
    All,
    Folder(FolderId),
    Tag(TagId),
    Trash,
    /// Items that were opened, the latest first.
    RecentlyUsed,
}

/// Where new or dropped items go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Destination {
    pub folder_id: Option<FolderId>,
    pub tag_id: Option<TagId>,
}

impl Destination {
    pub fn folder(folder_id: FolderId) -> Self {
        Self { folder_id: Some(folder_id), tag_id: None }
    }

    pub fn tag(tag_id: TagId) -> Self {
        Self { folder_id: None, tag_id: Some(tag_id) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropRejected {
    Trash,
}

impl View {
    /// The drop table of the plan: All and Inbox save to Inbox, a folder saves into itself,
    /// a tag saves to Inbox with that tag, Trash rejects.
    pub fn destination(self) -> Result<Destination, DropRejected> {
        match self {
            View::Inbox | View::All | View::RecentlyUsed => Ok(Destination::default()),
            View::Folder(folder_id) => Ok(Destination::folder(folder_id)),
            View::Tag(tag_id) => Ok(Destination::tag(tag_id)),
            View::Trash => Err(DropRejected::Trash),
        }
    }

    /// Whether the item belongs to this view. `subfolder_ids` are the children of a shown folder.
    pub fn contains(self, item: &Item, subfolder_ids: &[FolderId]) -> bool {
        if item.is_trashed() {
            return self == View::Trash;
        }
        match self {
            View::All => true,
            View::Inbox => item.folder_ids.is_empty(),
            View::Folder(folder_id) => item.folder_ids.iter().any(|id| *id == folder_id || subfolder_ids.contains(id)),
            View::Tag(tag_id) => item.tag_ids.contains(&tag_id),
            View::Trash => false,
            View::RecentlyUsed => item.opened_at.is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test per row of the plan's drop destination table.
    #[test]
    fn all_and_inbox_save_to_inbox() {
        assert_eq!(View::All.destination(), Ok(Destination::default()));
        assert_eq!(View::Inbox.destination(), Ok(Destination::default()));
    }

    #[test]
    fn folder_saves_into_that_folder() {
        assert_eq!(View::Folder(FolderId(4)).destination(), Ok(Destination::folder(FolderId(4))));
    }

    #[test]
    fn tag_saves_to_inbox_with_the_tag() {
        assert_eq!(View::Tag(TagId(2)).destination(), Ok(Destination::tag(TagId(2))));
    }

    #[test]
    fn trash_rejects() {
        assert_eq!(View::Trash.destination(), Err(DropRejected::Trash));
    }
}
