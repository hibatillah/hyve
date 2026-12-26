use anyhow::{Result, bail};
use rusqlite::Connection;

/// Append a new script to change the schema; never edit one that shipped.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE item (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        note TEXT NOT NULL DEFAULT '',
        link TEXT NOT NULL DEFAULT '',
        kind TEXT NOT NULL,
        width INTEGER NOT NULL,
        height INTEGER NOT NULL,
        file_size INTEGER NOT NULL,
        duration_millis INTEGER,
        quarter_turns INTEGER NOT NULL DEFAULT 0,
        flip_horizontal INTEGER NOT NULL DEFAULT 0,
        flip_vertical INTEGER NOT NULL DEFAULT 0,
        content_hash TEXT NOT NULL UNIQUE,
        date_taken INTEGER,
        added_at INTEGER NOT NULL,
        modified_at INTEGER NOT NULL,
        opened_at INTEGER,
        deleted_at INTEGER
    );
    CREATE TABLE folder (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        parent_id INTEGER REFERENCES folder(id) ON DELETE CASCADE,
        position INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE item_folder (
        item_id INTEGER NOT NULL REFERENCES item(id) ON DELETE CASCADE,
        folder_id INTEGER NOT NULL REFERENCES folder(id) ON DELETE CASCADE,
        PRIMARY KEY (item_id, folder_id)
    );
    CREATE INDEX item_folder_folder ON item_folder(folder_id);
    CREATE TABLE tag (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE
    );
    CREATE TABLE item_tag (
        item_id INTEGER NOT NULL REFERENCES item(id) ON DELETE CASCADE,
        tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
        PRIMARY KEY (item_id, tag_id)
    );
    CREATE INDEX item_tag_tag ON item_tag(tag_id);
    CREATE TABLE item_color (
        item_id INTEGER NOT NULL REFERENCES item(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        red INTEGER NOT NULL,
        green INTEGER NOT NULL,
        blue INTEGER NOT NULL,
        share REAL NOT NULL,
        PRIMARY KEY (item_id, position)
    );
    CREATE TABLE source_post (
        item_id INTEGER PRIMARY KEY REFERENCES item(id) ON DELETE CASCADE,
        platform TEXT NOT NULL,
        account TEXT NOT NULL,
        caption TEXT NOT NULL,
        posted_at INTEGER
    );
    CREATE TABLE setting (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
",
    "ALTER TABLE item ADD COLUMN rating INTEGER NOT NULL DEFAULT 0;",
];

pub const SCHEMA_VERSION: usize = MIGRATIONS.len();

pub(crate) fn migrate(connection: &mut Connection) -> Result<()> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let version = usize::try_from(version)?;
    if version > MIGRATIONS.len() {
        bail!("this library was written by a newer Hyve (schema {version})");
    }
    for (index, script) in MIGRATIONS.iter().enumerate().skip(version) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(script)?;
        transaction.pragma_update(None, "user_version", index as i64 + 1)?;
        transaction.commit()?;
    }
    Ok(())
}
