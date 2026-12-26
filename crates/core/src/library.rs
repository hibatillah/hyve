//! An in-memory picture of the library, and the questions the screens ask it.

use std::collections::{HashMap, HashSet};

use crate::{
    Filter, Folder, FolderId, Item, ItemId, MediaKind, Orientation, PaletteColor, Sort, Tag, TagId, View,
    color::palette_distance, sort::natural_compare,
};

#[derive(Clone, Debug, Default)]
pub struct Library {
    pub items: HashMap<ItemId, Item>,
    /// Ordered by position.
    pub folders: Vec<Folder>,
    /// Ordered by name.
    pub tags: Vec<Tag>,
}

/// What narrows the current view besides the view itself.
#[derive(Clone, Debug, Default)]
pub struct Query<'a> {
    pub filter: Filter,
    /// Ids matching the search text; `None` when the search box is empty.
    pub text_matches: Option<&'a HashSet<ItemId>>,
    /// Palette of an image dropped on search; results are ordered by likeness.
    pub similar_to: Option<&'a [PaletteColor]>,
    pub sort: Sort,
    pub include_subfolders: bool,
}

/// Palette distance above which an item is not shown as a similar color result.
pub const SIMILAR_PALETTE_LIMIT: f32 = 30.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub inbox: usize,
    pub all: usize,
    pub trash: usize,
    pub recent: usize,
}

impl Library {
    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.items.get(&id)
    }

    pub fn folder(&self, id: FolderId) -> Option<&Folder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    pub fn tag(&self, id: TagId) -> Option<&Tag> {
        self.tags.iter().find(|tag| tag.id == id)
    }

    pub fn tag_by_name(&self, name: &str) -> Option<&Tag> {
        let wanted = name.trim().to_lowercase();
        self.tags.iter().find(|tag| tag.name.to_lowercase() == wanted)
    }

    /// Folders directly inside `parent_id`, in order.
    pub fn children(&self, parent_id: Option<FolderId>) -> impl Iterator<Item = &Folder> {
        self.folders.iter().filter(move |folder| folder.parent_id == parent_id)
    }

    pub fn subfolder_ids(&self, folder_id: FolderId) -> Vec<FolderId> {
        self.children(Some(folder_id)).map(|folder| folder.id).collect()
    }

    /// Folders nest two levels at most.
    pub fn can_have_subfolder(&self, folder_id: FolderId) -> bool {
        self.folder(folder_id).is_some_and(|folder| folder.parent_id.is_none())
    }

    /// "Parent / Child" for a subfolder, otherwise the folder name.
    pub fn folder_path(&self, folder_id: FolderId) -> String {
        let Some(folder) = self.folder(folder_id) else { return String::new() };
        match folder.parent_id.and_then(|parent| self.folder(parent)) {
            Some(parent) => format!("{} / {}", parent.name, folder.name),
            None => folder.name.clone(),
        }
    }

    /// The ordered item ids the gallery shows.
    pub fn visible(&self, view: View, query: &Query) -> Vec<ItemId> {
        let subfolders = match view {
            View::Folder(folder_id) if query.include_subfolders => self.subfolder_ids(folder_id),
            _ => Vec::new(),
        };
        let mut items: Vec<&Item> = self
            .items
            .values()
            .filter(|item| view.contains(item, &subfolders))
            .filter(|item| query.filter.matches(item))
            .filter(|item| query.text_matches.is_none_or(|matches| matches.contains(&item.id)))
            .collect();
        match query.similar_to {
            Some(palette) => {
                let mut scored: Vec<(f32, ItemId)> = items
                    .iter()
                    .map(|item| (palette_distance(palette, &item.colors), item.id))
                    .filter(|(distance, _)| *distance <= SIMILAR_PALETTE_LIMIT)
                    .collect();
                scored.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                scored.into_iter().map(|(_, id)| id).collect()
            }
            None => {
                match view {
                    View::RecentlyUsed => items.sort_by_key(|item| (std::cmp::Reverse(item.opened_at), item.id)),
                    _ => items.sort_by(|a, b| query.sort.compare(a, b)),
                }
                items.into_iter().map(|item| item.id).collect()
            }
        }
    }

    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for item in self.items.values() {
            if item.is_trashed() {
                counts.trash += 1;
            } else {
                counts.all += 1;
                counts.inbox += usize::from(item.folder_ids.is_empty());
                counts.recent += usize::from(item.opened_at.is_some());
            }
        }
        counts
    }

    /// Live items per folder; with subfolders, a parent counts an item only once.
    pub fn folder_counts(&self, include_subfolders: bool) -> HashMap<FolderId, usize> {
        let parents: HashMap<FolderId, FolderId> =
            self.folders.iter().filter_map(|folder| folder.parent_id.map(|parent| (folder.id, parent))).collect();
        let mut counts = HashMap::new();
        let mut reached = HashSet::new();
        for item in self.items.values().filter(|item| !item.is_trashed()) {
            reached.clear();
            for folder_id in &item.folder_ids {
                reached.insert(*folder_id);
                if include_subfolders && let Some(parent) = parents.get(folder_id) {
                    reached.insert(*parent);
                }
            }
            for folder_id in &reached {
                *counts.entry(*folder_id).or_insert(0) += 1;
            }
        }
        counts
    }

    pub fn tag_counts(&self) -> HashMap<TagId, usize> {
        let mut counts = HashMap::new();
        for item in self.items.values().filter(|item| !item.is_trashed()) {
            for tag_id in &item.tag_ids {
                *counts.entry(*tag_id).or_insert(0) += 1;
            }
        }
        counts
    }

    /// The items shown on a folder card or a hover preview: last used for Recently used, else last added.
    pub fn covers(&self, view: View, limit: usize) -> Vec<ItemId> {
        let subfolders = match view {
            View::Folder(folder_id) => self.subfolder_ids(folder_id),
            _ => Vec::new(),
        };
        let mut items: Vec<&Item> = self.items.values().filter(|item| view.contains(item, &subfolders)).collect();
        match view {
            View::RecentlyUsed => items.sort_by_key(|item| (std::cmp::Reverse(item.opened_at), item.id)),
            _ => items.sort_by(|a, b| Sort::default().compare(a, b)),
        }
        items.into_iter().take(limit).map(|item| item.id).collect()
    }

    /// Most used tags inside a folder, for the folder card.
    pub fn folder_tags(&self, folder_id: FolderId, limit: usize) -> Vec<TagId> {
        let subfolders = self.subfolder_ids(folder_id);
        let view = View::Folder(folder_id);
        let mut uses: HashMap<TagId, usize> = HashMap::new();
        for item in self.items.values().filter(|item| view.contains(item, &subfolders)) {
            for tag_id in &item.tag_ids {
                *uses.entry(*tag_id).or_insert(0) += 1;
            }
        }
        let mut ranked: Vec<(TagId, usize)> = uses.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        ranked.into_iter().take(limit).map(|(tag_id, _)| tag_id).collect()
    }

    pub fn sort_tags(&mut self) {
        self.tags.sort_by(|a, b| natural_compare(&a.name, &b.name));
    }

    pub fn sort_folders(&mut self) {
        self.folders.sort_by_key(|folder| (folder.position, folder.id));
    }
}

/// A minimal item for tests across the workspace.
pub fn sample_item(id: ItemId, name: &str) -> Item {
    Item {
        id,
        name: name.to_string(),
        note: String::new(),
        link: String::new(),
        kind: MediaKind::Png,
        width: 400,
        height: 300,
        file_size: 1000,
        duration_millis: None,
        orientation: Orientation::default(),
        content_hash: format!("hash-{}", id.0),
        date_taken: None,
        added_at: id.0,
        modified_at: id.0,
        opened_at: None,
        rating: 0,
        deleted_at: None,
        folder_ids: Vec::new(),
        tag_ids: Vec::new(),
        colors: Vec::new(),
        source_post: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rgb;

    fn library() -> Library {
        let mut library = Library {
            folders: vec![
                Folder { id: FolderId(1), name: "Design".into(), parent_id: None, position: 0 },
                Folder { id: FolderId(2), name: "Posters".into(), parent_id: Some(FolderId(1)), position: 0 },
            ],
            ..Default::default()
        };
        for number in 1..=4 {
            library.items.insert(ItemId(number), sample_item(ItemId(number), &format!("item {number}")));
        }
        library.items.get_mut(&ItemId(1)).unwrap().folder_ids = vec![FolderId(1), FolderId(2)];
        library.items.get_mut(&ItemId(2)).unwrap().folder_ids = vec![FolderId(2)];
        library.items.get_mut(&ItemId(3)).unwrap().deleted_at = Some(1);
        library
    }

    #[test]
    fn recently_used_holds_opened_items_latest_first() {
        let mut library = Library::default();
        for (id, opened) in [(1, Some(10)), (2, None), (3, Some(20))] {
            let mut item = sample_item(ItemId(id), "picture");
            item.opened_at = opened;
            library.items.insert(item.id, item);
        }
        assert_eq!(library.visible(View::RecentlyUsed, &Query::default()), [ItemId(3), ItemId(1)]);
        assert_eq!(library.covers(View::RecentlyUsed, 1), [ItemId(3)]);
        assert_eq!(library.counts().recent, 2);
    }

    #[test]
    fn views_select_the_right_items() {
        let library = library();
        let query = Query { include_subfolders: true, ..Default::default() };
        assert_eq!(library.visible(View::All, &query), [ItemId(4), ItemId(2), ItemId(1)]);
        assert_eq!(library.visible(View::Inbox, &query), [ItemId(4)]);
        assert_eq!(library.visible(View::Trash, &query), [ItemId(3)]);
        assert_eq!(library.visible(View::Folder(FolderId(1)), &query), [ItemId(2), ItemId(1)]);
        assert_eq!(library.visible(View::Folder(FolderId(1)), &Query::default()), [ItemId(1)]);
    }

    #[test]
    fn counts_do_not_count_an_item_twice_in_a_parent() {
        let library = library();
        assert_eq!(library.counts(), Counts { inbox: 1, all: 3, trash: 1, recent: 0 });
        assert_eq!(library.folder_counts(true)[&FolderId(1)], 2);
        assert_eq!(library.folder_counts(false)[&FolderId(1)], 1);
        assert_eq!(library.folder_path(FolderId(2)), "Design / Posters");
    }

    #[test]
    fn only_top_level_folders_take_subfolders() {
        let library = library();
        assert!(library.can_have_subfolder(FolderId(1)));
        assert!(!library.can_have_subfolder(FolderId(2)));
    }

    #[test]
    fn search_matches_narrow_the_view() {
        let library = library();
        let matches = HashSet::from([ItemId(2)]);
        let query = Query { text_matches: Some(&matches), ..Default::default() };
        assert_eq!(library.visible(View::All, &query), [ItemId(2)]);
    }

    #[test]
    fn similar_colors_rank_by_likeness_and_drop_far_items() {
        let mut library = library();
        let paint = |library: &mut Library, id: i64, rgb: Rgb| {
            library.items.get_mut(&ItemId(id)).unwrap().colors = vec![PaletteColor { rgb, share: 1.0 }];
        };
        paint(&mut library, 1, Rgb(200, 30, 30));
        paint(&mut library, 2, Rgb(190, 40, 40));
        paint(&mut library, 4, Rgb(20, 20, 220));
        let palette = [PaletteColor { rgb: Rgb(190, 40, 40), share: 1.0 }];
        let query = Query { similar_to: Some(&palette), ..Default::default() };
        assert_eq!(library.visible(View::All, &query), [ItemId(2), ItemId(1)]);
    }
}
