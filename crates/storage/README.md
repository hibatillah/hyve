# hyve-storage

Original files and thumbnails.

- A local folder. Without a remote it is the only copy.
- `ObjectStore`: a remote. `R2Store` speaks the S3 API with signed URLs.
- With a remote, the local folder is a size-limited cache. Files waiting for upload are never removed.
- `Source`: where a file can be read from, a local path or a signed URL for streaming.

Depends on `hyve-core`. Test: `bash scripts/cargo.sh test -p hyve-storage`. The tests use a local stand-in, not real R2.

Not here: what an item is, or thumbnails of it (that is `app` and `media`).
