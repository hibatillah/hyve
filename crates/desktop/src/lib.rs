//! The Hyve window. State and actions live in `Hyve`; each screen area is its own folder.

mod benchmark;
mod folders;
mod gallery;
mod inspector;
mod preview;
mod search;
mod settings;
mod shell;
mod shortcuts;
pub mod startup;

pub use search::browse::Page;
pub use shell::Hyve;
