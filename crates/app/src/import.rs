//! Adding files. The slow part (`Importer::prepare`) runs off the main thread;
//! `App::add` then writes the result into the library.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, bail};
use hyve_core::{
    Destination, FolderId, Item, ItemId, MediaKind, Orientation, PaletteColor, SourcePost, filename, now_millis,
};
use hyve_media::Probe;
use hyve_storage::Storage;

use crate::{App, Change, THUMBNAIL_SIDE, actions::push_unique, history::Record};

/// Reads, hashes, and stores one file. Cheap to clone and safe to use from any thread.
#[derive(Clone)]
pub struct Importer {
    pub(crate) storage: Arc<Storage>,
    pub(crate) thumbnails: PathBuf,
}

/// A file that is stored and ready to become an item.
pub struct Prepared {
    pub source: PathBuf,
    pub content_hash: String,
    pub probe: Probe,
    pub file_size: u64,
    pub colors: Vec<PaletteColor>,
}

impl Importer {
    pub fn prepare(&self, source: &Path) -> Result<Prepared> {
        let name = source.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let metadata = std::fs::metadata(source).with_context(|| format!("{name} could not be read"))?;
        if !metadata.is_file() {
            bail!("{name} is not a file");
        }
        let inspection = hyve_media::inspect(source, THUMBNAIL_SIDE)?;
        let content_hash = hyve_media::hash_file(source)?;
        let colors = hyve_media::palette(&inspection.picture);
        std::fs::create_dir_all(&self.thumbnails)?;
        std::fs::write(
            self.thumbnails.join(format!("{content_hash}.thumbnail")),
            inspection.picture.encode_compact()?,
        )?;
        self.storage.add(&format!("originals/{content_hash}.{}", inspection.probe.kind.extension()), source)?;
        Ok(Prepared {
            source: source.to_path_buf(),
            content_hash,
            probe: inspection.probe,
            file_size: metadata.len(),
            colors,
        })
    }
}

/// What is known about a file beyond its bytes, such as the post it came from.
#[derive(Clone, Debug, Default)]
pub struct ImportDetails {
    pub name: Option<String>,
    pub link: Option<String>,
    pub source_post: Option<SourcePost>,
    pub folder_ids: Vec<FolderId>,
    pub tag_names: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    pub id: ItemId,
    /// False when the same content was already in the library.
    pub is_new: bool,
}

/// A dropped file and the folders it sat in below the dropped folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedFile {
    pub path: PathBuf,
    pub folders: Vec<String>,
}

/// Turns dropped files and folders into files to import. The second list names rejected files.
pub fn plan_import(paths: &[PathBuf]) -> (Vec<PlannedFile>, Vec<String>) {
    let mut files = Vec::new();
    let mut rejected = Vec::new();
    for path in paths {
        walk(path, &mut Vec::new(), true, &mut files, &mut rejected);
    }
    (files, rejected)
}

fn walk(
    path: &Path,
    folders: &mut Vec<String>,
    dropped: bool,
    files: &mut Vec<PlannedFile>,
    rejected: &mut Vec<String>,
) {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    // Explorer's own files inside a dropped folder are not worth a message.
    if !dropped && (name.starts_with('.') || ["desktop.ini", "thumbs.db"].contains(&name.to_lowercase().as_str())) {
        return;
    }
    if path.is_dir() {
        // Links are not followed, so a folder cannot contain itself.
        if path.is_symlink() {
            return;
        }
        folders.push(name);
        let mut entries: Vec<PathBuf> =
            std::fs::read_dir(path).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
        entries.sort();
        for entry in entries {
            walk(&entry, folders, false, files, rejected);
        }
        folders.pop();
        return;
    }
    let supported =
        path.extension().and_then(|extension| extension.to_str()).and_then(MediaKind::from_extension).is_some()
            || hyve_media::detect(path).is_some();
    if supported {
        files.push(PlannedFile { path: path.to_path_buf(), folders: folders.clone() });
    } else {
        rejected.push(name);
    }
}

impl App {
    pub fn importer(&self) -> Importer {
        Importer { storage: self.storage.clone(), thumbnails: self.paths.thumbnails() }
    }

    /// Writes a prepared file into the library. The same content is never stored twice:
    /// the new folder and tag go onto the existing item instead.
    pub fn add(
        &mut self,
        prepared: &Prepared,
        destination: Destination,
        folders: &[String],
        details: &ImportDetails,
        change: &mut Change,
    ) -> Result<Added> {
        let mut folder_ids = details.folder_ids.clone();
        let nested = self.folders_for(change, destination.folder_id, folders)?;
        folder_ids.extend(nested);
        let mut tag_ids = Vec::new();
        if let Some(tag) = destination.tag_id {
            tag_ids.push(tag);
        }
        for name in details.tag_names.iter().filter(|name| !name.trim().is_empty()) {
            tag_ids.push(self.ensure_tag(change, name)?);
        }
        folder_ids.retain(|id| self.library.folder(*id).is_some());

        let now = now_millis();
        let added = match self.database.find_by_hash(&prepared.content_hash)? {
            Some(id) => {
                let before = self.library.item(id).context("the existing item is missing")?.clone();
                let mut after = before.clone();
                after.deleted_at = None;
                folder_ids.iter().for_each(|folder| push_unique(&mut after.folder_ids, *folder));
                tag_ids.iter().for_each(|tag| push_unique(&mut after.tag_ids, *tag));
                if after.link.is_empty() {
                    after.link = details.link.clone().unwrap_or_default();
                }
                if after.source_post.is_none() {
                    after.source_post = details.source_post.clone();
                }
                if after != before {
                    after.modified_at = now;
                    self.database.save_item(&after)?;
                    self.library.items.insert(id, after.clone());
                    change.records.push(Record::Item { before: Some(before), after: Some(after) });
                }
                Added { id, is_new: false }
            }
            None => {
                let mut item = Item {
                    id: ItemId(0),
                    name: details
                        .name
                        .clone()
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| filename::name_from_path(&prepared.source)),
                    note: String::new(),
                    link: details.link.clone().unwrap_or_default(),
                    kind: prepared.probe.kind,
                    width: prepared.probe.width,
                    height: prepared.probe.height,
                    file_size: prepared.file_size,
                    duration_millis: prepared.probe.duration_millis,
                    orientation: Orientation::default(),
                    content_hash: prepared.content_hash.clone(),
                    date_taken: prepared.probe.date_taken,
                    added_at: now,
                    modified_at: now,
                    opened_at: None,
                    rating: 0,
                    deleted_at: None,
                    folder_ids: Vec::new(),
                    tag_ids: Vec::new(),
                    colors: prepared.colors.clone(),
                    source_post: details.source_post.clone(),
                };
                folder_ids.iter().for_each(|folder| push_unique(&mut item.folder_ids, *folder));
                tag_ids.iter().for_each(|tag| push_unique(&mut item.tag_ids, *tag));
                item.id = self.database.insert_item(&item)?;
                // Undoing an import moves the item to Trash, so no file is ever lost by Ctrl+Z.
                let trashed = Item { deleted_at: Some(now), ..item.clone() };
                change.records.push(Record::Item { before: Some(trashed), after: Some(item.clone()) });
                let id = item.id;
                self.library.items.insert(id, item);
                Added { id, is_new: true }
            }
        };
        self.sync.wake();
        Ok(added)
    }

    /// Prepares and adds one file on the calling thread; for tests, sample data, and the local API.
    pub fn import_file(
        &mut self,
        path: &Path,
        destination: Destination,
        details: &ImportDetails,
    ) -> Result<(Added, Change)> {
        let prepared = self.importer().prepare(path)?;
        let mut change = Change::new("Added");
        let added = self.add(&prepared, destination, &[], details, &mut change)?;
        Ok((added, change))
    }

    /// The folder for a file found under dropped folders: created as needed, two levels at most.
    fn folders_for(
        &mut self,
        change: &mut Change,
        base: Option<FolderId>,
        names: &[String],
    ) -> Result<Option<FolderId>> {
        let mut current = base;
        for name in names {
            if current.is_some_and(|folder| !self.library.can_have_subfolder(folder)) {
                break;
            }
            let existing = self
                .library
                .children(current)
                .find(|folder| folder.name.eq_ignore_ascii_case(name.trim()))
                .map(|folder| folder.id);
            current = Some(match existing {
                Some(id) => id,
                None => self.insert_folder(change, name, current)?,
            });
        }
        Ok(current)
    }
}
