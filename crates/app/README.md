# hyve-app

What Hyve does, with no GPUI, so it is tested without a window.

- `App`: open the library and change it. Every edit returns a `Change` that can be undone.
- `import`: plan files and folders, prepare in the background, then add. The same content is stored once.
- `files`: thumbnails, readable copies, export.
- `remote`: connect R2, upload in the background, back up the database.
- `sample`: fill an empty library with generated pictures.

Depends on `core`, `db`, `media`, `platform`, `storage`. Test: `bash scripts/cargo.sh test -p hyve-app`.

Not here: windows, keys, or drawing.
