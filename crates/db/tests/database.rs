use hyve_core::{Item, ItemId, PaletteColor, Rgb, Settings, SourcePost, library::sample_item};
use hyve_db::Database;

fn full_item(database: &mut Database) -> Item {
    let folder = database.insert_folder("Références", None).unwrap();
    let tag = database.insert_tag("Poster").unwrap();
    let mut item = sample_item(ItemId(0), "Sunset");
    item.note = "from the trip".into();
    item.link = "https://x.com/someone/status/1".into();
    item.folder_ids = vec![folder.id];
    item.tag_ids = vec![tag.id];
    item.colors = vec![PaletteColor { rgb: Rgb(200, 100, 50), share: 0.7 }];
    item.date_taken = Some(123);
    item.duration_millis = Some(4000);
    item.source_post = Some(SourcePost {
        platform: "x".into(),
        account: "@someone".into(),
        caption: "golden hour".into(),
        posted_at: Some(99),
    });
    item.id = database.insert_item(&item).unwrap();
    item
}

#[test]
fn an_item_round_trips_with_everything_attached() {
    let mut database = Database::open_in_memory().unwrap();
    let item = full_item(&mut database);
    assert_eq!(database.item(item.id).unwrap().unwrap(), item);
    assert_eq!(database.load_library().unwrap().items[&item.id], item);
    assert_eq!(database.find_by_hash(&item.content_hash).unwrap(), Some(item.id));
}

#[test]
fn search_covers_every_text_field_and_requires_every_word() {
    let mut database = Database::open_in_memory().unwrap();
    let item = full_item(&mut database);
    for text in ["sunset", "TRIP", "x.com", "poster", "références", "RÉFÉRENCES", "@someone", "golden", "gold trip"]
    {
        assert!(database.search(text).unwrap().contains(&item.id), "{text}");
    }
    assert!(database.search("golden missing").unwrap().is_empty());
    assert!(database.search("   ").unwrap().is_empty());
}

#[test]
fn a_deleted_item_can_be_saved_back_under_the_same_id() {
    let mut database = Database::open_in_memory().unwrap();
    let item = full_item(&mut database);
    database.delete_item(item.id).unwrap();
    assert_eq!(database.item(item.id).unwrap(), None);
    database.save_item(&item).unwrap();
    assert_eq!(database.item(item.id).unwrap().unwrap(), item);
}

#[test]
fn deleting_a_folder_removes_subfolders_and_membership_but_keeps_items() {
    let mut database = Database::open_in_memory().unwrap();
    let parent = database.insert_folder("Parent", None).unwrap();
    let child = database.insert_folder("Child", Some(parent.id)).unwrap();
    let mut item = sample_item(ItemId(0), "a");
    item.folder_ids = vec![child.id];
    let id = database.insert_item(&item).unwrap();
    database.delete_folder(parent.id).unwrap();
    assert!(database.folders().unwrap().is_empty());
    assert!(database.item(id).unwrap().unwrap().folder_ids.is_empty());
}

#[test]
fn tags_are_reused_whatever_their_case() {
    let mut database = Database::open_in_memory().unwrap();
    let first = database.insert_tag("Étude").unwrap();
    assert_eq!(database.insert_tag(" étude ").unwrap(), first);
}

#[test]
fn a_failed_transaction_leaves_nothing_behind() {
    let mut database = Database::open_in_memory().unwrap();
    let result: anyhow::Result<()> = database.transaction(|database| {
        database.insert_folder("Draft", None)?;
        anyhow::bail!("stop")
    });
    assert!(result.is_err());
    assert!(database.folders().unwrap().is_empty());
}

#[test]
fn settings_and_backup_survive_reopening_the_file() {
    let directory = std::env::temp_dir().join(format!("hyve-db-test-{}", std::process::id()));
    let path = directory.join("hyve.db");
    let settings = Settings { size: 300.0, translucent: false, ..Default::default() };
    {
        let mut database = Database::open(&path).unwrap();
        database.save_settings(&settings).unwrap();
        full_item(&mut database);
        database.backup_to(&directory.join("copy.db")).unwrap();
    }
    for file in [&path, &directory.join("copy.db")] {
        let database = Database::open(file).unwrap();
        assert_eq!(database.load_settings().unwrap(), settings);
        assert_eq!(database.load_library().unwrap().items.len(), 1);
    }
    std::fs::remove_dir_all(directory).unwrap();
}
