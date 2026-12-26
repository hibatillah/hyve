//! Editing and organizing. Each action applies at once and returns a `Change` for `commit`.

use anyhow::{Result, bail};
use hyve_core::{DAY_MILLIS, Folder, FolderId, Item, ItemId, TRASH_RETENTION_DAYS, Tag, TagId, Timestamp, now_millis};

use crate::{App, Change, history::Record};

impl App {
    /// Applies `edit` to each item that exists, saving only the ones it really changed.
    fn edit_items(&mut self, change: &mut Change, ids: &[ItemId], edit: impl Fn(&mut Item)) -> Result<()> {
        let now = now_millis();
        let edited: Vec<(Item, Item)> = ids
            .iter()
            .filter_map(|id| self.library.items.get(id))
            .filter_map(|before| {
                let mut after = before.clone();
                edit(&mut after);
                (after != *before).then(|| {
                    after.modified_at = now;
                    (before.clone(), after)
                })
            })
            .collect();
        self.database.transaction(|database| {
            for (_, after) in &edited {
                database.save_item(after)?;
            }
            Ok(())
        })?;
        for (before, after) in edited {
            self.library.items.insert(after.id, after.clone());
            change.records.push(Record::Item { before: Some(before), after: Some(after) });
        }
        Ok(())
    }

    fn change_items(&mut self, label: &str, ids: &[ItemId], edit: impl Fn(&mut Item)) -> Result<Change> {
        let mut change = Change::new(label);
        self.edit_items(&mut change, ids, edit)?;
        Ok(change)
    }

    pub fn rename(&mut self, id: ItemId, name: &str) -> Result<Change> {
        let name = name.trim();
        if name.is_empty() {
            bail!("a name cannot be empty");
        }
        self.change_items("Renamed", &[id], |item| item.name = name.to_string())
    }

    pub fn set_note(&mut self, id: ItemId, note: &str) -> Result<Change> {
        self.change_items("Note saved", &[id], |item| item.note = note.trim_end().to_string())
    }

    pub fn set_link(&mut self, id: ItemId, link: &str) -> Result<Change> {
        self.change_items("Link saved", &[id], |item| item.link = link.trim().to_string())
    }

    /// Turns by quarter turns, clockwise for positive steps.
    pub fn rotate(&mut self, ids: &[ItemId], steps: i8) -> Result<Change> {
        self.change_items("Rotated", ids, |item| item.orientation = item.orientation.rotated(steps))
    }

    pub fn flip(&mut self, ids: &[ItemId], horizontal: bool) -> Result<Change> {
        self.change_items("Flipped", ids, |item| {
            item.orientation = if horizontal {
                item.orientation.flipped_horizontally()
            } else {
                item.orientation.flipped_vertically()
            };
        })
    }

    pub fn add_to_folder(&mut self, ids: &[ItemId], folder_id: FolderId) -> Result<Change> {
        let Some(folder) = self.library.folder(folder_id) else { bail!("that folder no longer exists") };
        let label = format!("Added to {}", folder.name);
        self.change_items(&label, ids, |item| push_unique(&mut item.folder_ids, folder_id))
    }

    pub fn remove_from_folder(&mut self, ids: &[ItemId], folder_id: FolderId) -> Result<Change> {
        let subfolders = self.library.subfolder_ids(folder_id);
        let label = format!("Removed from {}", self.library.folder_path(folder_id));
        self.change_items(&label, ids, |item| {
            item.folder_ids.retain(|id| *id != folder_id && !subfolders.contains(id));
        })
    }

    /// Drag with Alt: leaves the folder being viewed and joins the target.
    pub fn move_to_folder(&mut self, ids: &[ItemId], from: FolderId, to: FolderId) -> Result<Change> {
        let Some(folder) = self.library.folder(to) else { bail!("that folder no longer exists") };
        let label = format!("Moved to {}", folder.name);
        let mut leaving = self.library.subfolder_ids(from);
        leaving.push(from);
        self.change_items(&label, ids, |item| {
            item.folder_ids.retain(|id| *id == to || !leaving.contains(id));
            push_unique(&mut item.folder_ids, to);
        })
    }

    pub fn set_rating(&mut self, ids: &[ItemId], rating: u8) -> Result<Change> {
        let rating = rating.min(5);
        let label = if rating == 0 { "Rating removed" } else { "Rated" };
        self.change_items(label, ids, |item| item.rating = rating)
    }

    /// Adds a tag by name, creating it when needed.
    pub fn add_tag(&mut self, ids: &[ItemId], name: &str) -> Result<Change> {
        let mut change = Change::new(format!("Tagged {}", name.trim()));
        let tag = self.ensure_tag(&mut change, name)?;
        self.edit_items(&mut change, ids, |item| push_unique(&mut item.tag_ids, tag))?;
        Ok(change)
    }

    pub fn remove_tag(&mut self, ids: &[ItemId], tag_id: TagId) -> Result<Change> {
        self.change_items("Tag removed", ids, |item| item.tag_ids.retain(|id| *id != tag_id))
    }

    pub(crate) fn ensure_tag(&mut self, change: &mut Change, name: &str) -> Result<TagId> {
        let name = name.trim();
        if name.is_empty() {
            bail!("a tag needs a name");
        }
        if let Some(tag) = self.library.tag_by_name(name) {
            return Ok(tag.id);
        }
        let tag = self.database.insert_tag(name)?;
        change.records.push(Record::Tag { before: None, after: Some(tag.clone()) });
        self.library.tags.push(tag.clone());
        self.library.sort_tags();
        Ok(tag.id)
    }

    pub fn rename_tag(&mut self, id: TagId, name: &str) -> Result<Change> {
        let name = name.trim();
        if name.is_empty() {
            bail!("a tag needs a name");
        }
        if self.library.tag_by_name(name).is_some_and(|other| other.id != id) {
            bail!("a tag named {name} already exists");
        }
        let mut change = Change::new("Tag renamed");
        if let Some(tag) = self.library.tags.iter_mut().find(|tag| tag.id == id) {
            let before = tag.clone();
            tag.name = name.to_string();
            self.database.save_tag(tag)?;
            change.records.push(Record::Tag { before: Some(before), after: Some(tag.clone()) });
            self.library.sort_tags();
        }
        Ok(change)
    }

    pub fn delete_tag(&mut self, id: TagId) -> Result<Change> {
        let mut change = Change::new("Tag deleted");
        let Some(tag): Option<Tag> = self.library.tag(id).cloned() else { return Ok(change) };
        let tagged: Vec<ItemId> =
            self.library.items.values().filter(|item| item.tag_ids.contains(&id)).map(|item| item.id).collect();
        // Items first, so undo recreates the tag before putting it back on them.
        self.edit_items(&mut change, &tagged, |item| item.tag_ids.retain(|tag| *tag != id))?;
        self.database.delete_tag(id)?;
        self.library.tags.retain(|tag| tag.id != id);
        change.records.push(Record::Tag { before: Some(tag), after: None });
        Ok(change)
    }

    /// Creates a folder; a parent must be a top-level folder.
    pub fn create_folder(&mut self, name: &str, parent_id: Option<FolderId>) -> Result<(FolderId, Change)> {
        let mut change = Change::new("Folder created");
        let id = self.insert_folder(&mut change, name, parent_id)?;
        Ok((id, change))
    }

    pub(crate) fn insert_folder(
        &mut self,
        change: &mut Change,
        name: &str,
        parent_id: Option<FolderId>,
    ) -> Result<FolderId> {
        let name = name.trim();
        if name.is_empty() {
            bail!("a folder needs a name");
        }
        if parent_id.is_some_and(|parent| !self.library.can_have_subfolder(parent)) {
            bail!("folders go two levels deep at most");
        }
        let folder = self.database.insert_folder(name, parent_id)?;
        change.records.push(Record::Folder { before: None, after: Some(folder.clone()) });
        let id = folder.id;
        self.library.folders.push(folder);
        self.library.sort_folders();
        Ok(id)
    }

    pub fn rename_folder(&mut self, id: FolderId, name: &str) -> Result<Change> {
        let name = name.trim();
        if name.is_empty() {
            bail!("a folder needs a name");
        }
        let mut change = Change::new("Folder renamed");
        if let Some(folder) = self.library.folders.iter_mut().find(|folder| folder.id == id) {
            let before = folder.clone();
            folder.name = name.to_string();
            self.database.save_folder(folder)?;
            change.records.push(Record::Folder { before: Some(before), after: Some(folder.clone()) });
        }
        Ok(change)
    }

    /// Removes a folder and its subfolders. The items stay in the library.
    pub fn delete_folder(&mut self, id: FolderId) -> Result<Change> {
        let mut change = Change::new("Folder deleted");
        let Some(folder) = self.library.folder(id).cloned() else { return Ok(change) };
        let mut removed: Vec<Folder> = self.library.children(Some(id)).cloned().collect();
        removed.push(folder);
        let ids: Vec<FolderId> = removed.iter().map(|folder| folder.id).collect();
        let members: Vec<ItemId> = self
            .library
            .items
            .values()
            .filter(|item| item.folder_ids.iter().any(|folder| ids.contains(folder)))
            .map(|item| item.id)
            .collect();
        self.edit_items(&mut change, &members, |item| item.folder_ids.retain(|folder| !ids.contains(folder)))?;
        self.database.delete_folder(id)?;
        self.library.folders.retain(|folder| !ids.contains(&folder.id));
        change.records.extend(removed.into_iter().map(|folder| Record::Folder { before: Some(folder), after: None }));
        Ok(change)
    }

    pub fn trash(&mut self, ids: &[ItemId]) -> Result<Change> {
        let now = now_millis();
        self.change_items("Moved to Trash", ids, |item| {
            item.deleted_at.get_or_insert(now);
        })
    }

    /// Back to every folder and tag it had.
    pub fn put_back(&mut self, ids: &[ItemId]) -> Result<Change> {
        self.change_items("Put back", ids, |item| item.deleted_at = None)
    }

    /// Permanently deletes items that are in Trash, with their files. This cannot be undone.
    pub fn delete_forever(&mut self, ids: &[ItemId]) -> Result<usize> {
        let doomed: Vec<Item> =
            ids.iter().filter_map(|id| self.library.item(*id)).filter(|item| item.is_trashed()).cloned().collect();
        for item in &doomed {
            self.database.delete_item(item.id)?;
            self.library.items.remove(&item.id);
            self.storage.delete(&item.storage_key())?;
            self.remove_derived_files(item);
        }
        let ids: Vec<ItemId> = doomed.iter().map(|item| item.id).collect();
        self.history.forget(&ids);
        self.sync.wake();
        Ok(ids.len())
    }

    /// Deletes what has been in Trash for 30 days.
    pub fn purge_expired_trash(&mut self, now: Timestamp) -> Result<usize> {
        let limit = now - TRASH_RETENTION_DAYS * DAY_MILLIS;
        let expired: Vec<ItemId> = self
            .library
            .items
            .values()
            .filter(|item| item.deleted_at.is_some_and(|deleted| deleted <= limit))
            .map(|item| item.id)
            .collect();
        self.delete_forever(&expired)
    }
}

pub(crate) fn push_unique<T: PartialEq + Ord>(list: &mut Vec<T>, value: T) {
    if !list.contains(&value) {
        list.push(value);
        list.sort();
    }
}
