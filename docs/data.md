# Data

Everything lives in `%LOCALAPPDATA%\Hyve` (or `HYVE_DATA_DIR`). Uninstalling does not delete it.

| Path | Holds |
| --- | --- |
| `hyve.db` | The library |
| `files\` | Original files, or their cache when R2 is connected |
| `thumbnails\` | `{content hash}.thumbnail` |
| `cache\` | Copies with readable names, for Open and Copy |
| `backups\` | Database copies |
| `logs\` | `hyve.log` |

## Tables

| Table | Holds |
| --- | --- |
| `item` | Name, note, link, kind, size, duration, orientation, content hash, dates |
| `folder` | Name, parent, position |
| `item_folder` | Which folders an item is in |
| `tag`, `item_tag` | Tags and their use |
| `item_color` | Palette colors and their share |
| `source_post` | Platform, account, caption, and time of a saved post |
| `setting` | Settings and changed shortcuts |

## Migrations

`crates/db/src/schema.rs` keeps a list of scripts; `user_version` says how many ran. Add a script to change the schema, never edit a shipped one. A library from a newer Hyve is refused.

## Trash

Trashed items are removed for good 30 days later, when Hyve starts.

## Backups

At most once a day while Hyve runs, and on demand in Settings > Storage. The newest seven are kept. With R2 connected, each is also uploaded. Restoring is manual and has no screen yet.
