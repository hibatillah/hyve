//! Each test runs one feature from start to stored result, on its own data folder.

use std::path::{Path, PathBuf};

use hyve_app::{App, Change, ImportDetails, plan_import};
use hyve_core::{DAY_MILLIS, Destination, ItemId, SourcePost, View, library::Query, now_millis};
use hyve_platform::Paths;

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("hyve-app-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("source")).unwrap();
        Self { root }
    }

    fn open(&self) -> App {
        // Never read the real R2 keys from tests.
        unsafe { std::env::set_var("HYVE_DATA_DIR", self.root.join("data")) };
        App::open(Paths::new(self.root.join("data"))).unwrap()
    }

    fn picture(&self, name: &str, seed: u64) -> PathBuf {
        let path = self.root.join("source").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        hyve_media::write_sample(&path, seed, 120).unwrap();
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn add(app: &mut App, path: &Path, destination: Destination) -> ItemId {
    let (added, change) = app.import_file(path, destination, &ImportDetails::default()).unwrap();
    app.commit(change);
    added.id
}

fn visible(app: &App, view: View) -> Vec<ItemId> {
    app.library().visible(view, &Query { include_subfolders: true, ..Default::default() })
}

#[test]
fn an_added_file_is_stored_with_thumbnail_palette_and_survives_a_restart() {
    let fixture = Fixture::new("add");
    let source = fixture.picture("Poster.png", 1);
    let id = {
        let mut app = fixture.open();
        add(&mut app, &source, Destination::default())
    };
    std::fs::remove_file(&source).unwrap();
    let app = fixture.open();
    let item = app.item(id).unwrap();
    assert_eq!(item.name, "Poster");
    assert!(item.width == 120 || item.height == 120);
    assert!(!item.colors.is_empty());
    assert!(app.thumbnail_path(item).exists());
    assert!(app.storage().open(&item.storage_key()).unwrap().exists());
    assert_eq!(visible(&app, View::Inbox), [id]);
}

#[test]
fn each_drop_destination_lands_where_the_table_says() {
    let fixture = Fixture::new("destinations");
    let mut app = fixture.open();
    let (folder, _) = app.create_folder("Posters", None).unwrap();
    app.add_tag(&[], "bold").unwrap();
    let tag = app.library().tag_by_name("bold").unwrap().id;
    let in_inbox = add(&mut app, &fixture.picture("a.png", 1), View::All.destination().unwrap());
    let in_folder = add(&mut app, &fixture.picture("b.png", 2), View::Folder(folder).destination().unwrap());
    let tagged = add(&mut app, &fixture.picture("c.png", 3), View::Tag(tag).destination().unwrap());
    assert!(View::Trash.destination().is_err());
    assert_eq!(visible(&app, View::Folder(folder)), [in_folder]);
    assert_eq!(visible(&app, View::Tag(tag)), [tagged]);
    let inbox = visible(&app, View::Inbox);
    assert!(inbox.contains(&in_inbox) && inbox.contains(&tagged) && !inbox.contains(&in_folder));
}

#[test]
fn the_same_content_is_not_stored_twice_but_gains_folder_and_tag() {
    let fixture = Fixture::new("duplicate");
    let mut app = fixture.open();
    let (folder, _) = app.create_folder("Posters", None).unwrap();
    let source = fixture.picture("a.png", 7);
    let first = add(&mut app, &source, Destination::default());
    let trashed = app.trash(&[first]).unwrap();
    app.commit(trashed);
    let details = ImportDetails { tag_names: vec!["bold".into()], ..Default::default() };
    let (added, _) = app.import_file(&source, Destination::folder(folder), &details).unwrap();
    assert_eq!((added.id, added.is_new), (first, false));
    let item = app.item(first).unwrap();
    assert_eq!(item.folder_ids, [folder]);
    assert_eq!(item.tag_ids.len(), 1);
    assert!(!item.is_trashed(), "adding it again brings it back");
    assert_eq!(app.library().items.len(), 1);
}

#[test]
fn a_dropped_windows_folder_becomes_folders_two_levels_deep() {
    let fixture = Fixture::new("folder-drop");
    let mut app = fixture.open();
    fixture.picture("Trip/a.png", 1);
    fixture.picture("Trip/Day one/b.png", 2);
    fixture.picture("Trip/Day one/Morning/c.png", 3);
    std::fs::write(fixture.root.join("source/Trip/notes.txt"), "no").unwrap();
    std::fs::write(fixture.root.join("source/Trip/desktop.ini"), "no").unwrap();
    let (files, rejected) = plan_import(&[fixture.root.join("source/Trip")]);
    assert_eq!((files.len(), rejected), (3, vec!["notes.txt".to_string()]));
    let mut change = Change::new("Added");
    let importer = app.importer();
    for file in &files {
        let prepared = importer.prepare(&file.path).unwrap();
        app.add(&prepared, Destination::default(), &file.folders, &ImportDetails::default(), &mut change).unwrap();
    }
    app.commit(change);
    let library = app.library();
    let trip = library.children(None).find(|folder| folder.name == "Trip").unwrap().id;
    let subfolders = library.subfolder_ids(trip);
    assert_eq!(subfolders.len(), 1, "the third level folds into the second");
    assert_eq!(library.folder_counts(false)[&subfolders[0]], 2);
    assert_eq!(library.folder_counts(true)[&trip], 3);
    app.undo().unwrap();
    assert!(app.library().folders.is_empty());
    assert_eq!(app.library().counts().all, 0);
}

#[test]
fn every_edit_can_be_undone_and_redone() {
    let fixture = Fixture::new("undo");
    let mut app = fixture.open();
    let (folder, _) = app.create_folder("A", None).unwrap();
    let (other, _) = app.create_folder("B", None).unwrap();
    let id = add(&mut app, &fixture.picture("a.png", 1), Destination::default());

    type Edit = fn(&mut App, ItemId, hyve_core::FolderId, hyve_core::FolderId) -> anyhow::Result<Change>;
    let edits: [Edit; 9] = [
        |app, id, _, _| app.rename(id, "Renamed"),
        |app, id, folder, _| app.add_to_folder(&[id], folder),
        |app, id, folder, other| app.move_to_folder(&[id], folder, other),
        |app, id, _, _| app.add_tag(&[id], "bold"),
        |app, id, _, _| app.set_note(id, "note"),
        |app, id, _, _| app.rotate(&[id], 1),
        |app, id, _, _| app.flip(&[id], true),
        |app, id, _, _| app.trash(&[id]),
        |app, id, _, _| app.put_back(&[id]),
    ];
    let mut states = vec![app.item(id).unwrap().clone()];
    for edit in edits {
        let change = edit(&mut app, id, folder, other).unwrap();
        assert!(!change.is_empty(), "{}", change.label);
        app.commit(change);
        states.push(app.item(id).unwrap().clone());
    }
    for expected in states.iter().rev().skip(1) {
        app.undo().unwrap();
        assert_eq!(app.item(id).unwrap(), expected);
    }
    for expected in &states[1..] {
        app.redo().unwrap();
        assert_eq!(app.item(id).unwrap(), expected);
    }
    assert_eq!(app.item(id).unwrap(), &fixture.open().item(id).unwrap().clone());
}

#[test]
fn deleting_folders_and_tags_can_be_undone() {
    let fixture = Fixture::new("undo-containers");
    let mut app = fixture.open();
    let (parent, _) = app.create_folder("Parent", None).unwrap();
    let (child, _) = app.create_folder("Child", Some(parent)).unwrap();
    assert!(app.create_folder("Deeper", Some(child)).is_err());
    let id = add(&mut app, &fixture.picture("a.png", 1), Destination::folder(child));
    app.add_tag(&[id], "bold").unwrap();
    let tag = app.library().tag_by_name("bold").unwrap().id;

    let change = app.delete_folder(parent).unwrap();
    app.commit(change);
    let change = app.delete_tag(tag).unwrap();
    app.commit(change);
    assert!(app.library().folders.is_empty() && app.library().tags.is_empty());
    app.undo().unwrap();
    app.undo().unwrap();
    assert_eq!(app.library().folders.len(), 2);
    assert_eq!(app.item(id).unwrap().folder_ids, [child]);
    assert_eq!(app.item(id).unwrap().tag_ids, [tag]);
}

#[test]
fn trash_is_emptied_after_thirty_days_and_only_from_trash() {
    let fixture = Fixture::new("purge");
    let mut app = fixture.open();
    let keep = add(&mut app, &fixture.picture("a.png", 1), Destination::default());
    let gone = add(&mut app, &fixture.picture("b.png", 2), Destination::default());
    let change = app.trash(&[gone]).unwrap();
    app.commit(change);
    let file = app.storage().local_path(&app.item(gone).unwrap().storage_key());
    assert_eq!(app.delete_forever(&[keep]).unwrap(), 0);
    assert_eq!(app.purge_expired_trash(now_millis() + 29 * DAY_MILLIS).unwrap(), 0);
    assert_eq!(app.purge_expired_trash(now_millis() + 31 * DAY_MILLIS).unwrap(), 1);
    assert!(app.item(gone).is_none() && !file.exists());
    while app.undo().unwrap().is_some() {}
    assert!(app.item(gone).is_none(), "undo never brings back a deleted file");
}

#[test]
fn post_details_are_searchable_and_settings_persist() {
    let fixture = Fixture::new("post");
    {
        let mut app = fixture.open();
        let details = ImportDetails {
            link: Some("https://x.com/a/status/9".into()),
            source_post: Some(SourcePost {
                platform: "x".into(),
                account: "@designer".into(),
                caption: "new poster series".into(),
                posted_at: Some(5),
            }),
            ..Default::default()
        };
        app.import_file(&fixture.picture("a.png", 1), Destination::default(), &details).unwrap();
        app.update_settings(|settings| settings.size = 333.0).unwrap();
        assert!(app.back_up().unwrap().exists());
    }
    let app = fixture.open();
    assert_eq!(app.search("designer series").unwrap().len(), 1);
    assert_eq!(app.settings().size, 333.0);
}

#[test]
fn a_readable_copy_carries_the_name_and_the_turn() {
    let fixture = Fixture::new("copy");
    let mut app = fixture.open();
    let id = add(&mut app, &fixture.picture("a.png", 2), Destination::default());
    app.rename(id, "My: poster").unwrap();
    app.rotate(&[id], 1).unwrap();
    let path = app.readable_copy_job(id).unwrap()().unwrap();
    assert_eq!(path.file_name().unwrap(), "My poster.png");
    let size = hyve_media::inspect(&path, 0).unwrap().probe;
    assert_eq!((size.width, size.height), app.item(id).unwrap().displayed_size());
}
