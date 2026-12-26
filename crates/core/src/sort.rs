use std::{cmp::Ordering, iter::Peekable};

use serde::{Deserialize, Serialize};

use crate::Item;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortKey {
    #[default]
    DateAdded,
    DateModified,
    LastOpened,
    Name,
    FileSize,
    Format,
    Duration,
}

impl SortKey {
    pub const ALL: [SortKey; 7] = [
        SortKey::DateAdded,
        SortKey::DateModified,
        SortKey::LastOpened,
        SortKey::Name,
        SortKey::FileSize,
        SortKey::Format,
        SortKey::Duration,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::DateAdded => "Date added",
            SortKey::DateModified => "Date modified",
            SortKey::LastOpened => "Last opened",
            SortKey::Name => "Name",
            SortKey::FileSize => "File size",
            SortKey::Format => "Format",
            SortKey::Duration => "Duration",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sort {
    pub key: SortKey,
    pub ascending: bool,
}

impl Default for Sort {
    fn default() -> Self {
        Self { key: SortKey::DateAdded, ascending: false }
    }
}

impl Sort {
    /// Ties are broken by id, so the order is always the same.
    pub fn compare(self, first: &Item, second: &Item) -> Ordering {
        let ordering = match self.key {
            SortKey::DateAdded => first.added_at.cmp(&second.added_at),
            SortKey::DateModified => first.modified_at.cmp(&second.modified_at),
            SortKey::LastOpened => first.opened_at.cmp(&second.opened_at),
            SortKey::Name => natural_compare(&first.name, &second.name),
            SortKey::FileSize => first.file_size.cmp(&second.file_size),
            SortKey::Format => first.kind.label().cmp(second.kind.label()),
            SortKey::Duration => first.duration_millis.cmp(&second.duration_millis),
        }
        .then(first.id.cmp(&second.id));
        if self.ascending { ordering } else { ordering.reverse() }
    }
}

fn take_digits(characters: &mut Peekable<impl Iterator<Item = char>>) -> String {
    let mut digits = String::new();
    while let Some(character) = characters.next_if(char::is_ascii_digit) {
        digits.push(character);
    }
    digits
}

/// Case-insensitive, with digit runs compared as numbers so "2" sorts before "10".
pub fn natural_compare(first: &str, second: &str) -> Ordering {
    let mut left = first.chars().flat_map(char::to_lowercase).peekable();
    let mut right = second.chars().flat_map(char::to_lowercase).peekable();
    loop {
        match (left.peek().copied(), right.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                let (a, b) = (take_digits(&mut left), take_digits(&mut right));
                let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
                let ordering = a.len().cmp(&b.len()).then_with(|| a.cmp(b));
                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
            (Some(a), Some(b)) => {
                if a != b {
                    return a.cmp(&b);
                }
                left.next();
                right.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ItemId, library::sample_item};

    #[test]
    fn numbers_in_names_sort_numerically() {
        let mut names = vec!["img10", "img2", "IMG1", "a"];
        names.sort_by(|a, b| natural_compare(a, b));
        assert_eq!(names, ["a", "IMG1", "img2", "img10"]);
    }

    #[test]
    fn every_key_orders_both_ways() {
        let mut small = sample_item(ItemId(1), "b");
        let mut large = sample_item(ItemId(2), "a");
        small.file_size = 1;
        large.file_size = 2;
        for key in SortKey::ALL {
            let ascending = Sort { key, ascending: true }.compare(&small, &large);
            let descending = Sort { key, ascending: false }.compare(&small, &large);
            assert_eq!(ascending, descending.reverse(), "{key:?}");
        }
        assert_eq!(Sort { key: SortKey::Name, ascending: true }.compare(&large, &small), Ordering::Less);
    }
}
