//! Where the user is and what narrows the list: page, history, search, and filters.

use hyve_app::App;
use hyve_core::{Destination, Filter, ItemId, PaletteColor, Query, View, view::DropRejected};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Items(View),
    /// The folder cards.
    Folders,
    /// All tags.
    Tags,
}

#[derive(Debug)]
pub struct Browse {
    pub page: Page,
    back: Vec<Page>,
    forward: Vec<Page>,
    pub text: String,
    pub filter: Filter,
    /// Colors of a picture dropped on the search box.
    pub similar: Option<Vec<PaletteColor>>,
}

impl Browse {
    pub fn new(view: View) -> Self {
        Self {
            page: Page::Items(view),
            back: Vec::new(),
            forward: Vec::new(),
            text: String::new(),
            filter: Filter::default(),
            similar: None,
        }
    }

    pub fn view(&self) -> Option<View> {
        match self.page {
            Page::Items(view) => Some(view),
            Page::Folders | Page::Tags => None,
        }
    }

    pub fn go(&mut self, page: Page) -> bool {
        if page == self.page {
            return false;
        }
        self.back.push(self.page);
        self.forward.clear();
        self.page = page;
        true
    }

    pub fn back(&mut self) -> bool {
        let Some(page) = self.back.pop() else { return false };
        self.forward.push(self.page);
        self.page = page;
        true
    }

    pub fn forward(&mut self) -> bool {
        let Some(page) = self.forward.pop() else { return false };
        self.back.push(self.page);
        self.page = page;
        true
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// True when search, a filter, or a similar-colors picture narrows the list.
    pub fn is_narrowed(&self) -> bool {
        !self.text.trim().is_empty() || !self.filter.is_empty() || self.similar.is_some()
    }

    pub fn clear_narrowing(&mut self) {
        self.text.clear();
        self.filter = Filter::default();
        self.similar = None;
    }

    /// Where a new file goes, or why it cannot be added here.
    pub fn destination(&self) -> Result<Destination, DropRejected> {
        match self.view() {
            Some(view) => view.destination(),
            None => Ok(Destination::default()),
        }
    }

    /// The items to show, in order.
    pub fn visible(&self, app: &App) -> Vec<ItemId> {
        let Some(view) = self.view() else { return Vec::new() };
        let text = self.text.trim();
        let matches = (!text.is_empty()).then(|| {
            app.search(text).unwrap_or_else(|error| {
                log::error!(target: "hyve", "search: {error:#}");
                Default::default()
            })
        });
        let settings = app.settings();
        app.library().visible(
            view,
            &Query {
                filter: self.filter.clone(),
                text_matches: matches.as_ref(),
                similar_to: self.similar.as_deref(),
                sort: settings.sort,
                include_subfolders: settings.include_subfolders,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyve_core::FolderId;

    #[test]
    fn history_goes_back_and_forward() {
        let mut browse = Browse::new(View::All);
        assert!(!browse.go(Page::Items(View::All)));
        browse.go(Page::Folders);
        browse.go(Page::Items(View::Folder(FolderId(1))));
        assert!(browse.back() && browse.page == Page::Folders);
        assert!(browse.forward() && browse.view() == Some(View::Folder(FolderId(1))));
        browse.back();
        browse.go(Page::Items(View::Inbox));
        assert!(!browse.can_go_forward());
    }

    #[test]
    fn nothing_can_be_added_to_trash() {
        assert!(Browse::new(View::Trash).destination().is_err());
    }
}
