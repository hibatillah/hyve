# hyve-core

Types and rules of Hyve. Pure Rust: no database, no file system, no GPUI.

| Module | Holds |
| --- | --- |
| `item` | `Item`, `Folder`, `Tag`, their ids, media kind, orientation |
| `library` | The in-memory library and `Query` |
| `view` | Inbox, All, folder, tag, Trash, and where a drop lands |
| `sort`, `filter` | Ordering and narrowing a list |
| `settings` | Every setting with its default |
| `shortcuts` | Every command, its default key, rebinding, and clashes |
| `color`, `filename` | Palette matching and safe file names |

Depends on no other Hyve crate. Test: `bash scripts/cargo.sh test -p hyve-core`.

Not here: storage, files, or anything on screen.
