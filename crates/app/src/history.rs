//! Undo and redo as before-and-after snapshots.

use anyhow::Result;
use hyve_core::{Folder, Item, ItemId, Tag};

use crate::App;

const DEPTH: usize = 200;

#[derive(Clone, Debug)]
// An item record is large, and records are few enough that boxing would only add noise.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Record {
    Item { before: Option<Item>, after: Option<Item> },
    Folder { before: Option<Folder>, after: Option<Folder> },
    Tag { before: Option<Tag>, after: Option<Tag> },
}

/// One thing the user did, undone or redone as a whole.
#[derive(Clone, Debug, Default)]
pub struct Change {
    /// Short description for the message with the Undo button, such as "Moved to Trash".
    pub label: String,
    pub(crate) records: Vec<Record>,
}

impl Change {
    pub fn new(label: impl Into<String>) -> Self {
        Self { label: label.into(), records: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

#[derive(Default)]
pub(crate) struct History {
    undo: Vec<Change>,
    redo: Vec<Change>,
}

impl History {
    /// Drops every trace of items that are gone for good.
    pub(crate) fn forget(&mut self, ids: &[ItemId]) {
        for stack in [&mut self.undo, &mut self.redo] {
            for change in stack.iter_mut() {
                change.records.retain(|record| match record {
                    Record::Item { before, after } => {
                        before.as_ref().or(after.as_ref()).is_none_or(|item| !ids.contains(&item.id))
                    }
                    _ => true,
                });
            }
            stack.retain(|change| !change.is_empty());
        }
    }
}

impl App {
    /// Keeps a change that was already applied, so it can be undone.
    pub fn commit(&mut self, change: Change) {
        if change.is_empty() {
            return;
        }
        self.history.redo.clear();
        self.history.undo.push(change);
        if self.history.undo.len() > DEPTH {
            self.history.undo.remove(0);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    /// Returns the label of what was undone.
    pub fn undo(&mut self) -> Result<Option<String>> {
        let Some(change) = self.history.undo.pop() else { return Ok(None) };
        self.restore(&change, false)?;
        let label = change.label.clone();
        self.history.redo.push(change);
        Ok(Some(label))
    }

    pub fn redo(&mut self) -> Result<Option<String>> {
        let Some(change) = self.history.redo.pop() else { return Ok(None) };
        self.restore(&change, true)?;
        let label = change.label.clone();
        self.history.undo.push(change);
        Ok(Some(label))
    }

    /// Puts every record into its `after` state (forward) or its `before` state.
    fn restore(&mut self, change: &Change, forward: bool) -> Result<()> {
        let mut folders = Vec::new();
        let mut tags = Vec::new();
        let mut items = Vec::new();
        // Later records win, so walk back to front when undoing.
        let mut records: Vec<&Record> = change.records.iter().collect();
        if !forward {
            records.reverse();
        }
        for record in records {
            match record {
                Record::Folder { before, after } => folders.push(pick(before, after, forward)),
                Record::Tag { before, after } => tags.push(pick(before, after, forward)),
                Record::Item { before, after } => items.push(pick(before, after, forward)),
            }
        }
        let result = self.database.transaction(|database| {
            // Parents before children, and containers before the items that point at them.
            let mut wanted: Vec<&Folder> = folders.iter().filter_map(|(want, _)| *want).collect();
            wanted.sort_by_key(|folder| folder.parent_id.is_some());
            for folder in wanted {
                database.save_folder(folder)?;
            }
            for tag in tags.iter().filter_map(|(want, _)| *want) {
                database.save_tag(tag)?;
            }
            for (want, had) in &items {
                match (want, had) {
                    (Some(item), _) => database.save_item(item)?,
                    (None, Some(item)) => database.delete_item(item.id)?,
                    (None, None) => {}
                }
            }
            for (want, had) in &folders {
                if let (None, Some(folder)) = (want, had) {
                    database.delete_folder(folder.id)?;
                }
            }
            for (want, had) in &tags {
                if let (None, Some(tag)) = (want, had) {
                    database.delete_tag(tag.id)?;
                }
            }
            Ok(())
        });
        self.reload()?;
        result
    }
}

/// The wanted state and the state being replaced.
fn pick<'a, T>(before: &'a Option<T>, after: &'a Option<T>, forward: bool) -> (Option<&'a T>, Option<&'a T>) {
    if forward { (after.as_ref(), before.as_ref()) } else { (before.as_ref(), after.as_ref()) }
}
