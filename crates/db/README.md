# hyve-db

SQLite storage: one file, created on first start, migrated by `schema`.

- Loads the whole library into `hyve_core::Library`; lists are filtered in memory.
- Text search runs in SQL (`search`).
- Holds settings, the upload queue, and backups.

Depends on `hyve-core`. Test: `bash scripts/cargo.sh test -p hyve-db`.

Not here: files on disk, or undo (that is `app`).
