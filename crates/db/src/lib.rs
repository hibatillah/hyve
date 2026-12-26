//! SQLite: migrations, queries, text search, and backup. One file, created on first start.

mod schema;
mod search;

use std::{collections::HashMap, path::Path, str::FromStr, time::Duration};

use anyhow::{Context, Result};
use hyve_core::{
    Folder, FolderId, Item, ItemId, Library, MediaKind, Orientation, PaletteColor, Rgb, Settings, SourcePost, Tag,
    TagId,
};
use rusqlite::{Connection, OptionalExtension, Row, backup::Backup, params};

pub use schema::SCHEMA_VERSION;

const SETTINGS_KEY: &str = "settings";

pub struct Database {
    connection: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path).with_context(|| format!("cannot open {}", path.display()))?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        Self::prepare(connection)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        connection.pragma_update(None, "foreign_keys", "ON")?;
        schema::migrate(&mut connection)?;
        search::register(&connection)?;
        Ok(Self { connection })
    }

    /// Runs `work` in one transaction; an error rolls everything back.
    pub fn transaction<T>(&mut self, work: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.connection.execute_batch("SAVEPOINT work")?;
        match work(self) {
            Ok(value) => {
                self.connection.execute_batch("RELEASE work")?;
                Ok(value)
            }
            Err(error) => {
                self.connection.execute_batch("ROLLBACK TO work; RELEASE work")?;
                Err(error)
            }
        }
    }

    pub fn load_library(&self) -> Result<Library> {
        let mut items: HashMap<ItemId, Item> = self
            .connection
            .prepare("SELECT * FROM item")?
            .query_map([], read_item)?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(|item| (item.id, item))
            .collect();

        let mut statement = self.connection.prepare("SELECT item_id, folder_id FROM item_folder ORDER BY folder_id")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if let Some(item) = items.get_mut(&ItemId(row.get(0)?)) {
                item.folder_ids.push(FolderId(row.get(1)?));
            }
        }
        let mut statement = self.connection.prepare("SELECT item_id, tag_id FROM item_tag ORDER BY tag_id")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if let Some(item) = items.get_mut(&ItemId(row.get(0)?)) {
                item.tag_ids.push(TagId(row.get(1)?));
            }
        }
        let mut statement = self
            .connection
            .prepare("SELECT item_id, red, green, blue, share FROM item_color ORDER BY item_id, position")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if let Some(item) = items.get_mut(&ItemId(row.get(0)?)) {
                item.colors.push(PaletteColor { rgb: Rgb(row.get(1)?, row.get(2)?, row.get(3)?), share: row.get(4)? });
            }
        }
        let mut statement = self.connection.prepare("SELECT * FROM source_post")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if let Some(item) = items.get_mut(&ItemId(row.get("item_id")?)) {
                item.source_post = Some(SourcePost {
                    platform: row.get("platform")?,
                    account: row.get("account")?,
                    caption: row.get("caption")?,
                    posted_at: row.get("posted_at")?,
                });
            }
        }

        let mut library = Library { items, folders: self.folders()?, tags: self.tags()? };
        library.sort_folders();
        library.sort_tags();
        Ok(library)
    }

    pub fn folders(&self) -> Result<Vec<Folder>> {
        let folders = self
            .connection
            .prepare("SELECT id, name, parent_id, position FROM folder ORDER BY position, id")?
            .query_map([], |row| {
                Ok(Folder {
                    id: FolderId(row.get(0)?),
                    name: row.get(1)?,
                    parent_id: row.get::<_, Option<i64>>(2)?.map(FolderId),
                    position: row.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(folders)
    }

    pub fn tags(&self) -> Result<Vec<Tag>> {
        let tags = self
            .connection
            .prepare("SELECT id, name FROM tag")?
            .query_map([], |row| Ok(Tag { id: TagId(row.get(0)?), name: row.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(tags)
    }

    pub fn item(&self, id: ItemId) -> Result<Option<Item>> {
        let Some(mut item) =
            self.connection.query_row("SELECT * FROM item WHERE id = ?1", [id.0], read_item).optional()?
        else {
            return Ok(None);
        };
        item.folder_ids = self.ids("SELECT folder_id FROM item_folder WHERE item_id = ?1 ORDER BY 1", id, FolderId)?;
        item.tag_ids = self.ids("SELECT tag_id FROM item_tag WHERE item_id = ?1 ORDER BY 1", id, TagId)?;
        item.colors = self
            .connection
            .prepare("SELECT red, green, blue, share FROM item_color WHERE item_id = ?1 ORDER BY position")?
            .query_map([id.0], |row| {
                Ok(PaletteColor { rgb: Rgb(row.get(0)?, row.get(1)?, row.get(2)?), share: row.get(3)? })
            })?
            .collect::<rusqlite::Result<_>>()?;
        item.source_post = self
            .connection
            .query_row("SELECT * FROM source_post WHERE item_id = ?1", [id.0], |row| {
                Ok(SourcePost {
                    platform: row.get("platform")?,
                    account: row.get("account")?,
                    caption: row.get("caption")?,
                    posted_at: row.get("posted_at")?,
                })
            })
            .optional()?;
        Ok(Some(item))
    }

    fn ids<T>(&self, query: &str, item_id: ItemId, make: impl Fn(i64) -> T) -> Result<Vec<T>> {
        let ids = self
            .connection
            .prepare_cached(query)?
            .query_map([item_id.0], |row| row.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(ids.into_iter().map(make).collect())
    }

    pub fn find_by_hash(&self, content_hash: &str) -> Result<Option<ItemId>> {
        Ok(self
            .connection
            .query_row("SELECT id FROM item WHERE content_hash = ?1", [content_hash], |row| row.get(0).map(ItemId))
            .optional()?)
    }

    /// Adds a new item with its folders, tags, colors, and post. The id in `item` is ignored.
    pub fn insert_item(&mut self, item: &Item) -> Result<ItemId> {
        self.transaction(|database| {
            database.connection.execute(
                "INSERT INTO item (name, kind, width, height, file_size, content_hash, added_at, modified_at)
                 VALUES ('', ?1, 0, 0, 0, ?2, 0, 0)",
                params![item.kind.extension(), item.content_hash],
            )?;
            let id = ItemId(database.connection.last_insert_rowid());
            database.write_item(id, item)?;
            Ok(id)
        })
    }

    /// Replaces everything stored for the item, creating it again under the same id if it was deleted.
    pub fn save_item(&mut self, item: &Item) -> Result<()> {
        self.transaction(|database| {
            database.connection.execute(
                "INSERT OR IGNORE INTO item (id, name, kind, width, height, file_size, content_hash, added_at, modified_at)
                 VALUES (?1, '', ?2, 0, 0, 0, ?3, 0, 0)",
                params![item.id.0, item.kind.extension(), item.content_hash],
            )?;
            database.write_item(item.id, item)
        })
    }

    fn write_item(&mut self, id: ItemId, item: &Item) -> Result<()> {
        let connection = &self.connection;
        connection.execute(
            "UPDATE item SET name = ?2, note = ?3, link = ?4, kind = ?5, width = ?6, height = ?7, file_size = ?8,
             duration_millis = ?9, quarter_turns = ?10, flip_horizontal = ?11, flip_vertical = ?12,
             content_hash = ?13, date_taken = ?14, added_at = ?15, modified_at = ?16, opened_at = ?17,
             deleted_at = ?18, rating = ?19 WHERE id = ?1",
            params![
                id.0,
                item.name,
                item.note,
                item.link,
                item.kind.extension(),
                item.width,
                item.height,
                item.file_size as i64,
                item.duration_millis.map(|value| value as i64),
                item.orientation.quarter_turns,
                item.orientation.flip_horizontal,
                item.orientation.flip_vertical,
                item.content_hash,
                item.date_taken,
                item.added_at,
                item.modified_at,
                item.opened_at,
                item.deleted_at,
                item.rating,
            ],
        )?;
        for table in ["item_folder", "item_tag", "item_color", "source_post"] {
            connection.execute(&format!("DELETE FROM {table} WHERE item_id = ?1"), [id.0])?;
        }
        for folder_id in &item.folder_ids {
            // A folder deleted since the snapshot was taken is skipped.
            connection.execute(
                "INSERT OR IGNORE INTO item_folder (item_id, folder_id) SELECT ?1, id FROM folder WHERE id = ?2",
                params![id.0, folder_id.0],
            )?;
        }
        for tag_id in &item.tag_ids {
            connection.execute(
                "INSERT OR IGNORE INTO item_tag (item_id, tag_id) SELECT ?1, id FROM tag WHERE id = ?2",
                params![id.0, tag_id.0],
            )?;
        }
        for (position, color) in item.colors.iter().enumerate() {
            connection.execute(
                "INSERT INTO item_color (item_id, position, red, green, blue, share) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id.0, position as i64, color.rgb.0, color.rgb.1, color.rgb.2, color.share],
            )?;
        }
        if let Some(post) = &item.source_post {
            connection.execute(
                "INSERT INTO source_post (item_id, platform, account, caption, posted_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id.0, post.platform, post.account, post.caption, post.posted_at],
            )?;
        }
        Ok(())
    }

    pub fn delete_item(&mut self, id: ItemId) -> Result<()> {
        self.connection.execute("DELETE FROM item WHERE id = ?1", [id.0])?;
        Ok(())
    }

    pub fn insert_folder(&mut self, name: &str, parent_id: Option<FolderId>) -> Result<Folder> {
        let position: i64 = self.connection.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM folder WHERE parent_id IS ?1",
            [parent_id.map(|id| id.0)],
            |row| row.get(0),
        )?;
        self.connection.execute(
            "INSERT INTO folder (name, parent_id, position) VALUES (?1, ?2, ?3)",
            params![name, parent_id.map(|id| id.0), position],
        )?;
        Ok(Folder { id: FolderId(self.connection.last_insert_rowid()), name: name.into(), parent_id, position })
    }

    /// Updates a folder, or creates it again under the same id.
    pub fn save_folder(&mut self, folder: &Folder) -> Result<()> {
        self.connection.execute(
            "INSERT INTO folder (id, name, parent_id, position) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET name = ?2, parent_id = ?3, position = ?4",
            params![folder.id.0, folder.name, folder.parent_id.map(|id| id.0), folder.position],
        )?;
        Ok(())
    }

    pub fn delete_folder(&mut self, id: FolderId) -> Result<()> {
        self.connection.execute("DELETE FROM folder WHERE id = ?1", [id.0])?;
        Ok(())
    }

    /// Returns the existing tag when the name matches one, ignoring case.
    pub fn insert_tag(&mut self, name: &str) -> Result<Tag> {
        let name = name.trim();
        let wanted = name.to_lowercase();
        if let Some(tag) = self.tags()?.into_iter().find(|tag| tag.name.to_lowercase() == wanted) {
            return Ok(tag);
        }
        self.connection.execute("INSERT INTO tag (name) VALUES (?1)", [name])?;
        Ok(Tag { id: TagId(self.connection.last_insert_rowid()), name: name.into() })
    }

    pub fn save_tag(&mut self, tag: &Tag) -> Result<()> {
        self.connection.execute(
            "INSERT INTO tag (id, name) VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET name = ?2",
            params![tag.id.0, tag.name],
        )?;
        Ok(())
    }

    pub fn delete_tag(&mut self, id: TagId) -> Result<()> {
        self.connection.execute("DELETE FROM tag WHERE id = ?1", [id.0])?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.connection.query_row("SELECT value FROM setting WHERE key = ?1", [key], |row| row.get(0)).optional()?)
    }

    pub fn set_setting(&mut self, key: &str, value: &str) -> Result<()> {
        self.connection.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<Settings> {
        // A damaged or missing document means defaults, never a start-up failure.
        let stored = self.setting(SETTINGS_KEY)?.and_then(|text| serde_json::from_str::<Settings>(&text).ok());
        Ok(stored.unwrap_or_default().sanitized())
    }

    pub fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        self.set_setting(SETTINGS_KEY, &serde_json::to_string(settings)?)
    }

    /// Writes a consistent copy of the database, also while it is in use.
    pub fn backup_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut target = Connection::open(path)?;
        Backup::new(&self.connection, &mut target)?.run_to_completion(256, Duration::from_millis(5), None)?;
        Ok(())
    }
}

fn read_item(row: &Row) -> rusqlite::Result<Item> {
    let extension: String = row.get("kind")?;
    Ok(Item {
        id: ItemId(row.get("id")?),
        name: row.get("name")?,
        note: row.get("note")?,
        link: row.get("link")?,
        kind: MediaKind::from_extension(&extension).unwrap_or(MediaKind::Png),
        width: row.get("width")?,
        height: row.get("height")?,
        file_size: row.get::<_, i64>("file_size")? as u64,
        duration_millis: row.get::<_, Option<i64>>("duration_millis")?.map(|value| value as u64),
        orientation: Orientation {
            quarter_turns: row.get("quarter_turns")?,
            flip_horizontal: row.get("flip_horizontal")?,
            flip_vertical: row.get("flip_vertical")?,
        },
        content_hash: row.get("content_hash")?,
        date_taken: row.get("date_taken")?,
        added_at: row.get("added_at")?,
        modified_at: row.get("modified_at")?,
        opened_at: row.get("opened_at")?,
        rating: row.get("rating")?,
        deleted_at: row.get("deleted_at")?,
        folder_ids: Vec::new(),
        tag_ids: Vec::new(),
        colors: Vec::new(),
        source_post: None,
    })
}

/// Parses a stored number setting.
pub fn parse_setting<T: FromStr>(value: Option<String>) -> Option<T> {
    value.and_then(|value| value.parse().ok())
}
