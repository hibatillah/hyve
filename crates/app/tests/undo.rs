//! Every action that returns a `Change` is undone and redone exactly.

use std::path::PathBuf;

use hyve_app::{App, Change, ImportDetails};
use hyve_core::{Destination, FolderId, ItemId, TagId};
use hyve_platform::Paths;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Everything the user can see, in a stable order.
fn snapshot(app: &App) -> String {
    let library = app.library();
    let mut items: Vec<_> = library.items.values().cloned().collect();
    items.sort_by_key(|item| item.id.0);
    for item in &mut items {
        item.folder_ids.sort_by_key(|id| id.0);
        item.tag_ids.sort_by_key(|id| id.0);
    }
    format!("{items:?}\n{:?}\n{:?}", library.folders, library.tags)
}

#[track_caller]
fn check(app: &mut App, name: &str, act: impl FnOnce(&mut App) -> anyhow::Result<Change>) {
    let before = snapshot(app);
    let change = act(app).unwrap_or_else(|error| panic!("{name}: {error:#}"));
    app.commit(change);
    let after = snapshot(app);
    assert_ne!(before, after, "{name} changed nothing");
    app.undo().unwrap().unwrap_or_else(|| panic!("{name}: nothing to undo"));
    assert_eq!(snapshot(app), before, "undo of {name}");
    app.redo().unwrap().unwrap_or_else(|| panic!("{name}: nothing to redo"));
    assert_eq!(snapshot(app), after, "redo of {name}");
}

#[test]
fn every_action_can_be_undone_and_redone() {
    let root = Folder(std::env::temp_dir().join(format!("hyve-app-{}-every-undo", std::process::id())));
    std::fs::create_dir_all(&root.0).unwrap();
    let mut app = App::open(Paths::new(root.0.join("data"))).unwrap();
    let ids: Vec<ItemId> = (0..3)
        .map(|seed| {
            let path = root.0.join(format!("{seed}.png"));
            hyve_media::write_sample(&path, seed, 64).unwrap();
            let (added, change) = app.import_file(&path, Destination::default(), &ImportDetails::default()).unwrap();
            app.commit(change);
            added.id
        })
        .collect();
    let first = ids[0];

    check(&mut app, "rename", |app| app.rename(first, "New name"));
    check(&mut app, "note", |app| app.set_note(first, "A note"));
    check(&mut app, "link", |app| app.set_link(first, "https://example.com"));
    check(&mut app, "rotate", |app| app.rotate(&ids, 1));
    check(&mut app, "flip", |app| app.flip(&ids, true));

    check(&mut app, "create folder", |app| Ok(app.create_folder("Parent", None)?.1));
    let parent: FolderId = app.library().folders[0].id;
    check(&mut app, "create subfolder", |app| Ok(app.create_folder("Child", Some(parent))?.1));
    let child = app.library().folders.iter().find(|folder| folder.name == "Child").unwrap().id;
    check(&mut app, "create other folder", |app| Ok(app.create_folder("Other", None)?.1));
    let other = app.library().folders.iter().find(|folder| folder.name == "Other").unwrap().id;
    check(&mut app, "rename folder", |app| app.rename_folder(other, "Renamed"));
    check(&mut app, "add to folder", |app| app.add_to_folder(&ids, child));
    check(&mut app, "add to second folder", |app| app.add_to_folder(&ids, other));
    check(&mut app, "remove from folder", |app| app.remove_from_folder(&ids[..1], other));
    check(&mut app, "move to folder", |app| app.move_to_folder(&ids[1..], child, other));

    check(&mut app, "add tag", |app| app.add_tag(&ids, "blue"));
    let tag: TagId = app.library().tags[0].id;
    check(&mut app, "remove tag", |app| app.remove_tag(&ids[..1], tag));
    check(&mut app, "rename tag", |app| app.rename_tag(tag, "green"));
    check(&mut app, "delete tag", |app| app.delete_tag(tag));

    check(&mut app, "delete folder with a subfolder", |app| app.delete_folder(parent));
    check(&mut app, "trash", |app| app.trash(&ids));
    check(&mut app, "put back", |app| app.put_back(&ids));
}
