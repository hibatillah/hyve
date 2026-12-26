//! R2: stored keys, the upload worker, and database backups.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::Duration,
};

use anyhow::{Context, Result};
use hyve_core::{DAY_MILLIS, Timestamp, now_millis};
use hyve_platform::credentials;
use hyve_storage::{R2Config, R2Store, Storage, Usage};

use crate::App;

/// How long a failed upload waits before the next try.
const RETRY_AFTER: Duration = Duration::from_secs(60);
const BACKUPS_KEPT: usize = 7;
const LAST_BACKUP_KEY: &str = "last_backup_at";

/// What the upload worker is doing, shown in Settings and the status message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncStatus {
    pub connected: bool,
    pub working: bool,
    pub last_error: Option<String>,
    /// Grows with every finished round, so the screen knows when to look again.
    pub rounds: u64,
}

enum Job {
    Sync,
    Upload { key: String, path: PathBuf },
}

pub(crate) struct Sync {
    jobs: Sender<Job>,
    pub(crate) status: Arc<Mutex<SyncStatus>>,
    cache_limit_megabytes: Arc<AtomicU64>,
}

impl Sync {
    pub(crate) fn start(storage: Arc<Storage>, cache_limit_megabytes: u64) -> Self {
        let (jobs, queue) = mpsc::channel();
        let status = Arc::new(Mutex::new(SyncStatus::default()));
        let cache_limit_megabytes = Arc::new(AtomicU64::new(cache_limit_megabytes));
        let (shared, limit) = (status.clone(), cache_limit_megabytes.clone());
        let spawned = std::thread::Builder::new().name("hyve-sync".into()).spawn(move || {
            loop {
                let job = match queue.recv_timeout(RETRY_AFTER) {
                    Ok(job) => job,
                    Err(RecvTimeoutError::Timeout) => Job::Sync,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                if !storage.has_remote() {
                    continue;
                }
                set(&shared, |status| status.working = true);
                let result = match job {
                    Job::Upload { key, path } => storage.upload_now(&key, &path),
                    Job::Sync => storage.process_pending().map(drop),
                }
                .and_then(|()| storage.trim_cache(limit.load(Ordering::Relaxed) * 1024 * 1024).map(drop));
                if let Err(error) = &result {
                    log::warn!(target: "hyve", "sync: {error:#}");
                }
                set(&shared, |status| {
                    status.working = false;
                    status.last_error = result.err().map(|error| format!("{error:#}"));
                    status.rounds += 1;
                });
            }
        });
        if let Err(error) = spawned {
            log::error!(target: "hyve", "the upload worker did not start: {error}");
        }
        Self { jobs, status, cache_limit_megabytes }
    }

    pub(crate) fn wake(&self) {
        let _ = self.jobs.send(Job::Sync);
    }

    pub(crate) fn set_cache_limit(&self, megabytes: u64) {
        if self.cache_limit_megabytes.swap(megabytes, Ordering::Relaxed) != megabytes {
            self.wake();
        }
    }
}

pub(crate) fn set(status: &Mutex<SyncStatus>, change: impl FnOnce(&mut SyncStatus)) {
    change(&mut status.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
}

/// Builds a client and checks that R2 accepts the keys. Waits for the network.
pub fn check_r2(config: &R2Config) -> Result<R2Store> {
    let store = R2Store::new(config)?;
    store.check()?;
    Ok(store)
}

/// Takes only the R2 values from a dotenv file.
pub fn read_r2_env_file(path: &Path) -> Result<R2Config> {
    let text = std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    R2Config::from_env_text(&text).context("the file does not have all S3_ values")
}

impl App {
    pub(crate) fn connect_stored_remote(&mut self) {
        match self.r2_config().and_then(|config| config.map(|config| R2Store::new(&config)).transpose()) {
            Ok(Some(store)) => {
                self.storage.set_remote(Some(Arc::new(store)));
                set(&self.sync.status, |status| status.connected = true);
                self.sync.wake();
            }
            Ok(None) => {}
            Err(error) => {
                log::warn!(target: "hyve", "cloud storage not connected: {error:#}");
                set(&self.sync.status, |status| status.last_error = Some(format!("{error:#}")));
            }
        }
    }

    pub fn r2_config(&self) -> Result<Option<R2Config>> {
        let Some(secret) = credentials::read(&credentials::target(credentials::R2, &self.paths.root))? else {
            return Ok(None);
        };
        Ok(Some(serde_json::from_str(&secret).context("the stored storage connection is damaged")?))
    }

    /// Stores the keys in Credential Manager and uploads everything that is only local.
    /// Check the keys with `check_r2` first.
    pub fn connect_r2(&mut self, config: &R2Config) -> Result<()> {
        let store = R2Store::new(config)?;
        credentials::write(&credentials::target(credentials::R2, &self.paths.root), &serde_json::to_string(config)?)?;
        self.storage.set_remote(Some(Arc::new(store)));
        set(&self.sync.status, |status| {
            status.connected = true;
            status.last_error = None;
        });
        for item in self.library.items.values() {
            self.storage.enqueue_upload(&item.storage_key())?;
        }
        self.sync.wake();
        Ok(())
    }

    /// Forgets the keys. Files that are only in R2 stay there and stop being available.
    pub fn disconnect_r2(&mut self) -> Result<()> {
        credentials::delete(&credentials::target(credentials::R2, &self.paths.root))?;
        self.storage.set_remote(None);
        set(&self.sync.status, |status| *status = SyncStatus::default());
        Ok(())
    }

    pub fn sync_status(&self) -> SyncStatus {
        self.sync.status.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    pub fn sync_now(&self) {
        self.sync.wake();
    }

    /// Walks the local folder, so keep it off hot paths.
    pub fn usage(&self) -> Result<Usage> {
        self.storage.usage()
    }

    /// Writes a copy of the database, keeps the newest seven, and uploads it when R2 is connected.
    pub fn back_up(&mut self) -> Result<PathBuf> {
        let now = now_millis();
        let name = format!("hyve-{}.db", now / 1000);
        let path = self.paths.backups().join(&name);
        self.database.backup_to(&path)?;
        self.database.set_setting(LAST_BACKUP_KEY, &now.to_string())?;
        let mut backups: Vec<PathBuf> = std::fs::read_dir(self.paths.backups())?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "db"))
            .collect();
        backups.sort();
        for old in backups.iter().rev().skip(BACKUPS_KEPT) {
            let _ = std::fs::remove_file(old);
        }
        let _ = self.sync.jobs.send(Job::Upload { key: format!("backups/{name}"), path: path.clone() });
        Ok(path)
    }

    pub fn last_backup_at(&self) -> Option<Timestamp> {
        hyve_db::parse_setting(self.database.setting(LAST_BACKUP_KEY).ok().flatten())
    }

    /// Once a day, when there is something to lose.
    pub fn back_up_if_due(&mut self) -> Result<bool> {
        let due = self.last_backup_at().is_none_or(|at| now_millis() - at >= DAY_MILLIS);
        if !due || self.library.items.is_empty() {
            return Ok(false);
        }
        self.back_up()?;
        Ok(true)
    }
}
