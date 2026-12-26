//! Windows specifics: where data lives, credentials, shell, clipboard, start-up, tray, and logs.

#[cfg(windows)]
pub mod clipboard;
#[cfg(windows)]
pub mod control;
#[cfg(windows)]
pub mod credentials;
pub mod log;
pub mod paths;
#[cfg(windows)]
pub mod popup;
#[cfg(windows)]
pub mod shell;
#[cfg(windows)]
pub mod system;
pub mod zoom;

pub use paths::Paths;

/// UTF-16 with a closing zero, as Windows expects.
#[cfg(windows)]
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
