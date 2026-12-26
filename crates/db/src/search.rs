use std::collections::HashSet;

use anyhow::Result;
use hyve_core::ItemId;
use rusqlite::{Connection, functions::FunctionFlags};

use crate::Database;

/// SQLite's own `lower` folds ASCII only, so search uses Rust's.
pub(crate) fn register(connection: &Connection) -> Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    connection.create_scalar_function("fold", 1, flags, |context| {
        Ok(context.get::<Option<String>>(0)?.unwrap_or_default().to_lowercase())
    })?;
    Ok(())
}

impl Database {
    /// Items whose name, note, link, tags, folders, account, or post text hold every word of `text`.
    pub fn search(&self, text: &str) -> Result<HashSet<ItemId>> {
        let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
        let mut statement = self.connection.prepare_cached(
            "SELECT id FROM item WHERE instr(fold(name), ?1) OR instr(fold(note), ?1) OR instr(fold(link), ?1)
             UNION SELECT item_id FROM item_tag JOIN tag ON tag.id = tag_id WHERE instr(fold(tag.name), ?1)
             UNION SELECT item_id FROM item_folder JOIN folder ON folder.id = folder_id
                   WHERE instr(fold(folder.name), ?1)
             UNION SELECT item_id FROM source_post WHERE instr(fold(account), ?1) OR instr(fold(caption), ?1)",
        )?;
        let mut matches: Option<HashSet<ItemId>> = None;
        for word in words {
            let found =
                statement.query_map([word], |row| row.get(0).map(ItemId))?.collect::<rusqlite::Result<HashSet<_>>>()?;
            matches = Some(match matches {
                Some(previous) => previous.intersection(&found).copied().collect(),
                None => found,
            });
        }
        Ok(matches.unwrap_or_default())
    }
}
