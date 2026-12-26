//! What Hyve does: open the library, add items, edit, organize, undo, and keep cloud storage in step.
//! No GPUI, so all of it is tested without a window.

mod actions;
mod files;
mod history;
mod import;
mod remote;
pub mod sample;
mod transfer;
mod updates;

use std::{collections::HashSet, sync::Arc};

use anyhow::{Context, Result};
use hyve_core::{Item, ItemId, Library, Settings, Timestamp, now_millis};
use hyve_db::Database;
use hyve_platform::Paths;
use hyve_storage::Storage;

pub use files::THUMBNAIL_SIDE;
pub use history::Change;
pub use import::{Added, ImportDetails, Importer, PlannedFile, Prepared, plan_import};
pub use remote::{SyncStatus, check_r2, read_r2_env_file};
pub use transfer::{DeleteOld, Download, Move};
pub use updates::{LATEST_RELEASE, Update, check_for_update};

pub use hyve_storage::{R2Config, Source, Usage};

pub struct App {
    paths: Paths,
    database: Database,
    storage: Arc<Storage>,
    library: Library,
    settings: Settings,
    history: history::History,
    sync: remote::Sync,
}

impl App {
    /// Opens the library in `paths`, creating it on first start, and connects cloud storage when keys are stored.
    pub fn open(paths: Paths) -> Result<Self> {
        paths.create_all()?;
        let database = Database::open(&paths.database()).context("the library database could not be opened")?;
        let storage = Arc::new(Storage::new(&paths.originals())?);
        let library = database.load_library()?;
        let settings = database.load_settings()?;
        let sync = remote::Sync::start(storage.clone(), settings.cache_limit_megabytes);
        let mut app = Self { paths, database, storage, library, settings, history: history::History::default(), sync };
        app.connect_stored_remote();
        app.purge_expired_trash(now_millis())?;
        Ok(app)
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn item(&self, id: ItemId) -> Option<&Item> {
        self.library.item(id)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes settings, keeps numbers in range, and saves them.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let mut settings = self.settings.clone();
        change(&mut settings);
        let settings = settings.sanitized();
        if settings != self.settings {
            self.database.save_settings(&settings)?;
            self.sync.set_cache_limit(settings.cache_limit_megabytes);
            self.settings = settings;
        }
        Ok(())
    }

    pub fn search(&self, text: &str) -> Result<HashSet<ItemId>> {
        self.database.search(text)
    }

    /// Records that an item was opened, for the "Last opened" order.
    pub fn mark_opened(&mut self, id: ItemId, at: Timestamp) -> Result<()> {
        if let Some(item) = self.library.items.get_mut(&id) {
            item.opened_at = Some(at);
            self.database.save_item(item)?;
        }
        Ok(())
    }

    fn reload(&mut self) -> Result<()> {
        self.library = self.database.load_library()?;
        Ok(())
    }
}
