//! Original files: a local folder, any S3-compatible remote, a size-limited cache,
//! and a queue of uploads that survives restarts.
//!
//! Without a remote the local folder is the only copy. With one, the local folder is a cache.

mod r2;

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::SystemTime,
};

use anyhow::{Context, Result, bail};

pub use r2::{R2Config, R2Store};

pub trait ObjectStore: Send + Sync {
    fn put(&self, key: &str, source: &Path) -> Result<()>;
    fn fetch(&self, key: &str, destination: &Path) -> Result<()>;
    /// Deleting a missing object succeeds.
    fn delete(&self, key: &str) -> Result<()>;
    fn exists(&self, key: &str) -> Result<bool>;
    /// A temporary URL that answers range requests, for streaming.
    fn stream_url(&self, key: &str) -> Option<String>;
}

/// Where a player or decoder can read an original from.
#[derive(Debug)]
pub enum Source {
    File(PathBuf),
    Url(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub files: u64,
    pub bytes: u64,
    pub pending_uploads: u64,
}

pub struct Storage {
    originals: PathBuf,
    pending: PathBuf,
    remote: RwLock<Option<Arc<dyn ObjectStore>>>,
    /// Held while the queue is processed, so two workers never upload the same file.
    queue: Mutex<()>,
    /// While above zero, the cache is not trimmed.
    holds: AtomicUsize,
}

/// Keeps every cached file until dropped.
pub struct CacheHold<'a>(&'a AtomicUsize);

impl Drop for CacheHold<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

const UPLOAD: &str = "upload";
const DELETE: &str = "delete";

impl Storage {
    pub fn new(root: &Path) -> Result<Self> {
        let originals = root.to_path_buf();
        let pending = root.join(".pending");
        fs::create_dir_all(&originals)?;
        fs::create_dir_all(&pending)?;
        Ok(Self { originals, pending, remote: RwLock::new(None), queue: Mutex::new(()), holds: AtomicUsize::new(0) })
    }

    pub fn set_remote(&self, remote: Option<Arc<dyn ObjectStore>>) {
        *self.remote.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = remote;
    }

    pub fn remote(&self) -> Option<Arc<dyn ObjectStore>> {
        self.remote.read().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    pub fn has_remote(&self) -> bool {
        self.remote().is_some()
    }

    /// Path the key has in the local folder, whether or not the file is there.
    pub fn local_path(&self, key: &str) -> PathBuf {
        key.split('/').fold(self.originals.clone(), |path, part| path.join(part))
    }

    /// Copies a file in under `key` and queues its upload.
    pub fn add(&self, key: &str, source: &Path) -> Result<()> {
        check_key(key)?;
        let destination = self.local_path(key);
        if !destination.exists() {
            write_atomically(&destination, |partial| {
                fs::copy(source, partial).with_context(|| format!("cannot copy {}", source.display()))?;
                Ok(())
            })?;
        }
        self.mark(DELETE, key, false)?;
        self.mark(UPLOAD, key, true)
    }

    /// Queues an upload for a file that is already local, for example after the remote is first set up.
    pub fn enqueue_upload(&self, key: &str) -> Result<()> {
        check_key(key)?;
        if self.local_path(key).exists() {
            self.mark(UPLOAD, key, true)?;
        }
        Ok(())
    }

    /// The local file, downloading it from the remote first when it is not cached.
    pub fn open(&self, key: &str) -> Result<PathBuf> {
        check_key(key)?;
        let path = self.local_path(key);
        if path.exists() {
            touch(&path);
            return Ok(path);
        }
        let Some(remote) = self.remote() else { bail!("the file {key} is missing from the library folder") };
        write_atomically(&path, |partial| remote.fetch(key, partial))?;
        Ok(path)
    }

    /// The cached file when there is one, otherwise a streaming URL, so nothing is downloaded in full.
    pub fn source(&self, key: &str) -> Result<Source> {
        check_key(key)?;
        let path = self.local_path(key);
        if path.exists() {
            touch(&path);
            return Ok(Source::File(path));
        }
        match self.remote().and_then(|remote| remote.stream_url(key)) {
            Some(url) => Ok(Source::Url(url)),
            None => bail!("the file {key} is missing from the library folder"),
        }
    }

    /// Removes the local copy and queues the remote one, so this never waits for the network.
    pub fn delete(&self, key: &str) -> Result<()> {
        check_key(key)?;
        self.mark(UPLOAD, key, false)?;
        match fs::remove_file(self.local_path(key)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        self.mark(DELETE, key, true)
    }

    /// Runs queued uploads and deletions. Stops at the first failure and keeps the rest queued.
    pub fn process_pending(&self) -> Result<usize> {
        let Some(remote) = self.remote() else { return Ok(0) };
        let _guard = self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut done = 0;
        for key in self.queued(DELETE)? {
            remote.delete(&key)?;
            self.mark(DELETE, &key, false)?;
            done += 1;
        }
        for key in self.queued(UPLOAD)? {
            let path = self.local_path(&key);
            if path.exists() && !remote.exists(&key)? {
                remote.put(&key, &path)?;
                done += 1;
            }
            self.mark(UPLOAD, &key, false)?;
        }
        Ok(done)
    }

    /// Uploads a file outside the queue, for database backups.
    pub fn upload_now(&self, key: &str, source: &Path) -> Result<()> {
        check_key(key)?;
        let Some(remote) = self.remote() else { bail!("cloud storage is not connected") };
        remote.put(key, source)
    }

    /// Frees cached originals, oldest first, until at most `limit_bytes` remain.
    /// Only files the remote already holds are removed; without a remote nothing is.
    pub fn trim_cache(&self, limit_bytes: u64) -> Result<u64> {
        let Some(remote) = self.remote() else { return Ok(0) };
        if self.holds.load(Ordering::SeqCst) > 0 {
            return Ok(0);
        }
        let queued: std::collections::HashSet<String> = self.queued(UPLOAD)?.into_iter().collect();
        let mut files = self.local_files()?;
        let mut total: u64 = files.iter().map(|file| file.length).sum();
        files.sort_by_key(|file| file.used_at);
        let mut freed = 0;
        for file in files {
            if total <= limit_bytes {
                break;
            }
            if queued.contains(&file.key) || !remote.exists(&file.key)? {
                continue;
            }
            fs::remove_file(self.local_path(&file.key))?;
            total -= file.length;
            freed += file.length;
        }
        Ok(freed)
    }

    pub fn hold_cache(&self) -> CacheHold<'_> {
        self.holds.fetch_add(1, Ordering::SeqCst);
        CacheHold(&self.holds)
    }

    pub fn usage(&self) -> Result<Usage> {
        let files = self.local_files()?;
        Ok(Usage {
            files: files.len() as u64,
            bytes: files.iter().map(|file| file.length).sum(),
            pending_uploads: self.queued(UPLOAD)?.len() as u64,
        })
    }

    fn local_files(&self) -> Result<Vec<LocalFile>> {
        let mut files = Vec::new();
        let mut directories = vec![(self.originals.clone(), String::new())];
        while let Some((directory, prefix)) = directories.pop() {
            for entry in fs::read_dir(directory)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let metadata = entry.metadata()?;
                if metadata.is_dir() {
                    directories.push((entry.path(), format!("{prefix}{name}/")));
                } else {
                    files.push(LocalFile {
                        key: format!("{prefix}{name}"),
                        length: metadata.len(),
                        used_at: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    });
                }
            }
        }
        Ok(files)
    }

    fn marker(&self, kind: &str, key: &str) -> PathBuf {
        self.pending.join(format!("{kind}~{}", key.replace('/', "~")))
    }

    fn mark(&self, kind: &str, key: &str, present: bool) -> Result<()> {
        let path = self.marker(kind, key);
        if present {
            fs::write(path, b"")?;
        } else if path.exists() {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    fn queued(&self, kind: &str) -> Result<Vec<String>> {
        let prefix = format!("{kind}~");
        let mut keys = Vec::new();
        for entry in fs::read_dir(&self.pending)? {
            if let Some(rest) = entry?.file_name().to_string_lossy().strip_prefix(&prefix) {
                keys.push(rest.replace('~', "/"));
            }
        }
        keys.sort();
        Ok(keys)
    }
}

struct LocalFile {
    key: String,
    length: u64,
    used_at: SystemTime,
}

/// Puts `key` in `to` and reads it back, byte for byte. The source is `local`, or `from` when that file is not here.
pub fn copy_verified(
    from: &dyn ObjectStore,
    to: &dyn ObjectStore,
    key: &str,
    local: &Path,
    scratch: &Path,
) -> Result<()> {
    check_key(key)?;
    fs::create_dir_all(scratch)?;
    let (fetched, copy) = (scratch.join("source"), scratch.join("copy"));
    let source = if local.exists() {
        local
    } else {
        from.fetch(key, &fetched)?;
        &fetched
    };
    // An earlier, interrupted move may have left the right bytes there already.
    let matches = |copy: &Path| -> Result<bool> {
        to.fetch(key, copy)?;
        same_content(source, copy)
    };
    if !(to.exists(key)? && matches(&copy)?) {
        to.put(key, source)?;
        if !matches(&copy)? {
            bail!("the copy of {key} does not match the original");
        }
    }
    let _ = fs::remove_file(&fetched);
    let _ = fs::remove_file(&copy);
    Ok(())
}

fn same_content(first: &Path, second: &Path) -> Result<bool> {
    if fs::metadata(first)?.len() != fs::metadata(second)?.len() {
        return Ok(false);
    }
    let mut readers = [BufReader::new(fs::File::open(first)?), BufReader::new(fs::File::open(second)?)];
    loop {
        let [left, right] = &mut readers;
        let (left, right) = (left.fill_buf()?, right.fill_buf()?);
        let length = left.len().min(right.len());
        if length == 0 {
            return Ok(left.len() == right.len());
        }
        if left[..length] != right[..length] {
            return Ok(false);
        }
        readers.iter_mut().for_each(|reader| reader.consume(length));
    }
}

/// Keys are relative, forward-slash paths made by Hyve; anything else is refused.
fn check_key(key: &str) -> Result<()> {
    let valid = !key.is_empty()
        && key.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part.chars().all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
        });
    if !valid {
        bail!("invalid storage key: {key}");
    }
    Ok(())
}

/// The destination appears only when `write` succeeded.
fn write_atomically(destination: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let parent = destination.parent().context("destination has no folder")?;
    fs::create_dir_all(parent)?;
    let name = destination.file_name().context("destination has no name")?.to_string_lossy();
    let unique = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_nanos());
    let partial = parent.join(format!(".{name}.{}.{unique}.part", std::process::id()));
    let result = write(&partial).and_then(|()| Ok(fs::rename(&partial, destination)?));
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

/// The modification time doubles as "last used" for the cache.
fn touch(path: &Path) {
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_modified(SystemTime::now());
    }
}
