//! A small file log behind the `log` macros. Secrets and file contents never go in it.

use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::Result;

const MAXIMUM_BYTES: u64 = 2 * 1024 * 1024;

struct FileLogger {
    file: Mutex<File>,
}

impl ::log::Log for FileLogger {
    fn enabled(&self, metadata: &::log::Metadata) -> bool {
        // Other crates may print URLs or paths at lower levels.
        let own = metadata.target().starts_with("hyve");
        metadata.level() <= if own { ::log::Level::Info } else { ::log::Level::Error }
    }

    fn log(&self, record: &::log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        if let Ok(mut file) = self.file.lock() {
            let _ = writeln!(file, "{seconds} {} {}: {}", record.level(), record.target(), record.args());
        }
    }

    fn flush(&self) {
        if let Ok(mut file) = self.file.lock() {
            let _ = file.flush();
        }
    }
}

/// Starts logging to `directory/hyve.log`, keeping one previous file. Panics are logged too.
pub fn start(directory: &Path) -> Result<()> {
    std::fs::create_dir_all(directory)?;
    let path = directory.join("hyve.log");
    if std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > MAXIMUM_BYTES) {
        let _ = std::fs::rename(&path, directory.join("hyve.previous.log"));
    }
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    if ::log::set_boxed_logger(Box::new(FileLogger { file: Mutex::new(file) })).is_ok() {
        ::log::set_max_level(::log::LevelFilter::Info);
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            ::log::error!(target: "hyve", "panic: {panic}");
            ::log::logger().flush();
            default_hook(panic);
        }));
    }
    Ok(())
}
