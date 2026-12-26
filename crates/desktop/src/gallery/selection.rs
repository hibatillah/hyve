//! Which items are selected, and how clicks and keys change that.

use std::collections::HashSet;

use hyve_core::ItemId;

#[derive(Clone, Debug, Default)]
pub struct Selection {
    ids: HashSet<ItemId>,
    /// Where a Shift range starts.
    anchor: Option<ItemId>,
    /// The item the keyboard is on; the preview and Rename use it.
    cursor: Option<ItemId>,
}

impl Selection {
    pub fn contains(&self, id: ItemId) -> bool {
        self.ids.contains(&id)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn cursor(&self) -> Option<ItemId> {
        self.cursor.filter(|id| self.ids.contains(id))
    }

    /// The selected items in the order they are on screen.
    pub fn in_order(&self, order: &[ItemId]) -> Vec<ItemId> {
        order.iter().copied().filter(|id| self.ids.contains(id)).collect()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn only(&mut self, id: ItemId) {
        self.ids.clear();
        self.ids.insert(id);
        self.anchor = Some(id);
        self.cursor = Some(id);
    }

    /// Ctrl+click.
    pub fn toggle(&mut self, id: ItemId) {
        if self.ids.remove(&id) {
            self.cursor = self.ids.iter().next().copied();
        } else {
            self.ids.insert(id);
            self.cursor = Some(id);
        }
        self.anchor = Some(id);
    }

    /// Shift+click: everything from the anchor to `id`.
    pub fn range(&mut self, id: ItemId, order: &[ItemId]) {
        let position = |wanted: ItemId| order.iter().position(|other| *other == wanted);
        let Some(end) = position(id) else { return };
        let start = self.anchor.and_then(position).unwrap_or(end);
        self.ids = order[start.min(end)..=start.max(end)].iter().copied().collect();
        self.anchor = Some(order[start]);
        self.cursor = Some(id);
    }

    pub fn all(&mut self, order: &[ItemId]) {
        self.ids = order.iter().copied().collect();
        self.anchor = order.first().copied();
        self.cursor = self.cursor.filter(|id| self.ids.contains(id)).or(self.anchor);
    }

    /// The result of a selection box: `base` plus what the box covers.
    pub fn boxed(&mut self, base: &Selection, covered: impl IntoIterator<Item = ItemId>) {
        self.ids.clone_from(&base.ids);
        let mut last = None;
        for id in covered {
            self.ids.insert(id);
            last = Some(id);
        }
        self.anchor = base.anchor.or(last);
        self.cursor = last.or(base.cursor);
    }

    /// Drops items that left the screen, such as after a filter or Move to Trash.
    pub fn keep(&mut self, order: &[ItemId]) {
        if self.ids.is_empty() {
            return;
        }
        let shown: HashSet<ItemId> = order.iter().copied().collect();
        self.ids.retain(|id| shown.contains(id));
        self.anchor = self.anchor.filter(|id| shown.contains(id));
        if self.cursor.is_none_or(|id| !self.ids.contains(&id)) {
            self.cursor = order.iter().copied().find(|id| self.ids.contains(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(values: &[i64]) -> Vec<ItemId> {
        values.iter().copied().map(ItemId).collect()
    }

    #[test]
    fn shift_selects_a_range_from_the_last_plain_click() {
        let order = ids(&[1, 2, 3, 4, 5]);
        let mut selection = Selection::default();
        selection.only(ItemId(4));
        selection.range(ItemId(2), &order);
        assert_eq!(selection.in_order(&order), ids(&[2, 3, 4]));
        selection.range(ItemId(5), &order);
        assert_eq!(selection.in_order(&order), ids(&[4, 5]));
    }

    #[test]
    fn ctrl_toggles_and_hidden_items_are_dropped() {
        let order = ids(&[1, 2, 3]);
        let mut selection = Selection::default();
        selection.toggle(ItemId(1));
        selection.toggle(ItemId(3));
        selection.toggle(ItemId(1));
        assert_eq!(selection.in_order(&order), ids(&[3]));
        selection.all(&order);
        selection.keep(&ids(&[2]));
        assert_eq!(selection.len(), 1);
        assert_eq!(selection.cursor(), Some(ItemId(2)));
    }

    #[test]
    fn a_box_adds_to_what_was_selected_before_it() {
        let mut base = Selection::default();
        base.only(ItemId(1));
        let mut selection = base.clone();
        selection.boxed(&base, ids(&[2, 3]));
        assert_eq!(selection.len(), 3);
        selection.boxed(&base, []);
        assert_eq!(selection.len(), 1);
    }
}
