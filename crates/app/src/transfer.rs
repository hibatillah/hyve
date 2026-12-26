//! Moving to another storage, deleting what the old one still holds, and downloading what is only in the cloud.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use anyhow::{Context, Result, bail};
use hyve_platform::credentials;
use hyve_storage::{ObjectStore, R2Config, R2Store, Storage, copy_verified};

use crate::{App, remote::set};

const OLD_KEYS_KEY: &str = "old_storage_keys";

/// Copies files to the new storage. Run it off the UI thread, then give the result to `finish_move`.
pub struct Move {
    storage: Arc<Storage>,
    old: Arc<dyn ObjectStore>,
    new: R2Store,
    files: Vec<(String, PathBuf)>,
    scratch: PathBuf,
}

impl Move {
    pub fn total(&self) -> usize {
        self.files.len()
    }

    /// Every returned key was read back from the new storage and matched.
    pub fn run(&self, done: &AtomicUsize) -> Result<Vec<String>> {
        self.new.check()?;
        let _hold = self.storage.hold_cache();
        let mut copied = Vec::new();
        for (key, local) in &self.files {
            copy_verified(&*self.old, &self.new, key, local, &self.scratch)?;
            copied.push(key.clone());
            done.fetch_add(1, Ordering::Relaxed);
        }
        Ok(copied)
    }
}

/// Fetches originals that are only in the cloud.
pub struct Download {
    storage: Arc<Storage>,
    keys: Vec<String>,
}

impl Download {
    pub fn total(&self) -> usize {
        self.keys.len()
    }

    pub fn run(&self, done: &AtomicUsize) -> Result<()> {
        let _hold = self.storage.hold_cache();
        for key in &self.keys {
            self.storage.open(key)?;
            done.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

/// Deletes what a finished move left in the old storage.
pub struct DeleteOld {
    old: R2Store,
    keys: Vec<String>,
}

impl DeleteOld {
    pub fn total(&self) -> usize {
        self.keys.len()
    }

    pub fn run(&self, done: &AtomicUsize) -> Result<()> {
        for key in &self.keys {
            self.old.delete(key)?;
            done.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }
}

impl App {
    fn old_target(&self) -> String {
        credentials::target(&format!("{}-previous", credentials::R2), &self.paths.root)
    }

    /// The storage a move left behind, until its files are deleted or kept.
    pub fn old_storage(&self) -> Result<Option<R2Config>> {
        let Some(secret) = credentials::read(&self.old_target())? else { return Ok(None) };
        Ok(Some(serde_json::from_str(&secret).context("the stored old connection is damaged")?))
    }

    /// The keys a move has to copy: every original, and the database backups kept here.
    fn cloud_files(&self) -> Vec<(String, PathBuf)> {
        let originals = self.library.items.values().map(|item| {
            let key = item.storage_key();
            let local = self.storage.local_path(&key);
            (key, local)
        });
        let backups = std::fs::read_dir(self.paths.backups()).into_iter().flatten().flatten().filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.ends_with(".db").then(|| (format!("backups/{name}"), entry.path()))
        });
        originals.chain(backups).collect()
    }

    /// The copy still to do; `copied` holds what an earlier round already verified.
    pub fn plan_move(&self, config: &R2Config, copied: &[String]) -> Result<Move> {
        let (Some(current), Some(old)) = (self.r2_config()?, self.storage.remote()) else {
            bail!("connect a storage before moving to another one");
        };
        if current.overlaps(config) {
            bail!("that is the storage you use now; choose another bucket or folder");
        }
        if self.old_storage()?.is_some() {
            bail!("delete or keep the files of the last move first");
        }
        let copied: std::collections::HashSet<&String> = copied.iter().collect();
        let files = self.cloud_files().into_iter().filter(|(key, _)| !copied.contains(key)).collect();
        let new = R2Store::new(config)?;
        Ok(Move { storage: self.storage.clone(), old, new, files, scratch: self.paths.root.join("transfer") })
    }

    /// Switches to the new storage when it holds everything. Returns false while files are still missing there.
    pub fn finish_move(&mut self, config: &R2Config, copied: &[String]) -> Result<bool> {
        if !self.plan_move(config, copied)?.files.is_empty() {
            return Ok(false);
        }
        let Some(current) = self.r2_config()? else { bail!("the storage was disconnected during the move") };
        self.database.set_setting(OLD_KEYS_KEY, &serde_json::to_string(copied)?)?;
        credentials::write(&self.old_target(), &serde_json::to_string(&current)?)?;
        let target = credentials::target(credentials::R2, &self.paths.root);
        credentials::write(&target, &serde_json::to_string(config)?)?;
        self.storage.set_remote(Some(Arc::new(R2Store::new(config)?)));
        set(&self.sync.status, |status| status.last_error = None);
        self.sync.wake();
        Ok(true)
    }

    pub fn plan_delete_old(&self) -> Result<DeleteOld> {
        let (Some(current), Some(old)) = (self.r2_config()?, self.old_storage()?) else {
            bail!("connect the new storage before deleting the old files");
        };
        if current.overlaps(&old) {
            bail!("the old storage is the one in use, so nothing was deleted");
        }
        let keys = self.database.setting(OLD_KEYS_KEY)?.context("the list of moved files is missing")?;
        Ok(DeleteOld { old: R2Store::new(&old)?, keys: serde_json::from_str(&keys)? })
    }

    /// Stops offering to delete the old files; they stay where they are.
    pub fn forget_old_storage(&mut self) -> Result<()> {
        credentials::delete(&self.old_target())?;
        self.database.set_setting(OLD_KEYS_KEY, "[]")?;
        Ok(())
    }

    pub fn cloud_only(&self) -> Download {
        let keys = self
            .library
            .items
            .values()
            .map(|item| item.storage_key())
            .filter(|key| !self.storage.local_path(key).exists())
            .collect();
        Download { storage: self.storage.clone(), keys }
    }
}
