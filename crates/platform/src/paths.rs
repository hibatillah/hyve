use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Overrides the data folder, for tests and trial runs.
pub const DATA_DIRECTORY_VARIABLE: &str = "HYVE_DATA_DIR";

/// Every folder Hyve writes to. Uninstalling never touches them.
#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// `%LOCALAPPDATA%\Hyve`, or the folder named by `HYVE_DATA_DIR`.
    pub fn from_environment() -> Result<Self> {
        if let Some(root) = std::env::var_os(DATA_DIRECTORY_VARIABLE).filter(|value| !value.is_empty()) {
            return Ok(Self::new(PathBuf::from(root)));
        }
        let local = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
        Ok(Self::new(Path::new(&local).join("Hyve")))
    }

    /// True when the data folder is not the user's real one.
    pub fn is_overridden() -> bool {
        std::env::var_os(DATA_DIRECTORY_VARIABLE).is_some_and(|value| !value.is_empty())
    }

    pub fn database(&self) -> PathBuf {
        self.root.join("hyve.db")
    }

    pub fn originals(&self) -> PathBuf {
        self.root.join("files")
    }

    pub fn thumbnails(&self) -> PathBuf {
        self.root.join("thumbnails")
    }

    /// Copies with readable names, made for "Open" and "Copy".
    pub fn exports(&self) -> PathBuf {
        self.root.join("cache")
    }

    pub fn backups(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    pub fn create_all(&self) -> Result<()> {
        for directory in [self.originals(), self.thumbnails(), self.exports(), self.backups(), self.logs()] {
            std::fs::create_dir_all(&directory).with_context(|| format!("cannot create {}", directory.display()))?;
        }
        Ok(())
    }
}
