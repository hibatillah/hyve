//! Getting at an item's files: thumbnail, original, readable copy, export.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result};
use hyve_core::{Item, ItemId, filename};
use hyve_storage::{Source, Storage};

use crate::App;

/// Longest side of a stored thumbnail, sharp up to the largest tile on a 150% screen.
pub const THUMBNAIL_SIDE: u32 = 640;

impl App {
    pub fn storage(&self) -> Arc<Storage> {
        self.storage.clone()
    }

    pub fn thumbnail_path(&self, item: &Item) -> PathBuf {
        self.paths.thumbnails().join(format!("{}.thumbnail", item.content_hash))
    }

    /// The original as a local file or a streaming URL, without downloading it in full.
    pub fn source(&self, id: ItemId) -> Result<Source> {
        self.storage.source(&self.require(id)?.storage_key())
    }

    /// A copy of the original under the item's own name, turned as shown, for Open and Copy.
    /// May download the file, so call it off the main thread through `readable_copy_job`.
    pub fn readable_copy_job(&self, id: ItemId) -> Result<impl FnOnce() -> Result<PathBuf> + Send + use<>> {
        let item = self.require(id)?.clone();
        let storage = self.storage.clone();
        let directory = self.paths.exports().join(item.id.0.to_string());
        Ok(move || {
            let original = storage.open(&item.storage_key())?;
            std::fs::create_dir_all(&directory)?;
            let name = format!("{}.{}", filename::sanitize(&item.name), item.kind.extension());
            hyve_media::export(&original, &directory.join(name), item.kind, item.orientation)
        })
    }

    /// Writes the item to a path the user chose. Run off the main thread.
    pub fn export_job(
        &self,
        id: ItemId,
        destination: &Path,
    ) -> Result<impl FnOnce() -> Result<PathBuf> + Send + use<>> {
        let item = self.require(id)?.clone();
        let storage = self.storage.clone();
        let destination = destination.to_path_buf();
        Ok(move || {
            let original = storage.open(&item.storage_key())?;
            hyve_media::export(&original, &destination, item.kind, item.orientation)
        })
    }

    /// Remakes a missing thumbnail. Run off the main thread.
    pub fn thumbnail_job(&self, id: ItemId) -> Result<impl FnOnce() -> Result<PathBuf> + Send + use<>> {
        let item = self.require(id)?;
        let (key, path) = (item.storage_key(), self.thumbnail_path(item));
        let storage = self.storage.clone();
        Ok(move || {
            let original = storage.open(&key)?;
            let picture = hyve_media::decode(&original, THUMBNAIL_SIDE)?;
            std::fs::write(&path, picture.encode_compact()?)?;
            Ok(path)
        })
    }

    pub(crate) fn remove_derived_files(&self, item: &Item) {
        let _ = std::fs::remove_file(self.thumbnail_path(item));
        let _ = std::fs::remove_dir_all(self.paths.exports().join(item.id.0.to_string()));
    }

    fn require(&self, id: ItemId) -> Result<&Item> {
        self.library.item(id).context("that item no longer exists")
    }
}
