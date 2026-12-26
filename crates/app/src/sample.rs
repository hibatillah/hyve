//! A demo library made of generated pictures.

use anyhow::Result;
use hyve_core::Destination;

use crate::{App, ImportDetails};

const FOLDERS: [&str; 4] = ["Posters", "Interfaces", "Photography", "Illustration"];
const TAGS: [&str; 6] = ["minimal", "bold", "type", "color", "layout", "reference"];

/// Adds `count` pictures spread over folders and tags. Does nothing when the library has items.
pub fn populate(app: &mut App, count: usize, longest_side: u32) -> Result<()> {
    if !app.library().items.is_empty() {
        return Ok(());
    }
    let mut folders = Vec::new();
    for name in FOLDERS {
        folders.push(app.create_folder(name, None)?.0);
    }
    let directory = app.paths().root.join("sample-source");
    std::fs::create_dir_all(&directory)?;
    for index in 0..count {
        let path = directory.join(format!("Sample {}.png", index + 1));
        hyve_media::write_sample(&path, index as u64, longest_side)?;
        let details = ImportDetails {
            // Every fifth picture stays in Inbox.
            folder_ids: (index % 5 != 0).then(|| folders[index % folders.len()]).into_iter().collect(),
            tag_names: (index % 3 == 0).then(|| TAGS[index % TAGS.len()].to_string()).into_iter().collect(),
            ..Default::default()
        };
        app.import_file(&path, Destination::default(), &details)?;
        std::fs::remove_file(path)?;
    }
    std::fs::remove_dir(directory)?;
    Ok(())
}
