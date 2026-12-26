# Storage

`hyve-storage` keeps originals under a key made from the content hash.

## Without R2

The local folder is the only copy.

## With R2

- An added file is written locally and queued for upload.
- The queue is a set of files on disk, so it survives a restart. Failed uploads are retried every 60 seconds.
- The local folder becomes a cache with a size limit (Settings > Storage). Files waiting for upload are never removed.
- A missing file is downloaded when needed. Video streams from a signed URL with range requests, without downloading the whole file.
- Deleting for good queues the removal in R2.

Keys are under the prefix set in Settings, `desktop/` by default.

## Connecting

Enter the keys in Settings > Storage, or import them once from an env file:

```
hyve.exe --import-r2-env <path>
```

The file needs `S3_ENDPOINT`, `S3_REGION`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY`, and `S3_BUCKET`. The keys are checked, then stored in Windows Credential Manager. They are never written to the log or the database.

## Testing status

`crates/storage/tests` runs the queue, cache, and errors against a local stand-in server.

`crates/desktop/tests/real_r2.rs` runs against real R2 under `desktop-test/`: upload, reopen with the stored keys, download, database backup, and playing and seeking a streamed video without saving it to disk. It removes its objects afterwards and only runs on request:

```sh
HYVE_R2_TEST_ENV=<env file> HYVE_R2_TEST_VIDEO=<long mp4> \
  bash scripts/cargo.sh test -p hyve-desktop --test real_r2 -- --ignored --nocapture
```

Measured once with a local server: playing 2 s, seeking to 48 s, and playing 3 s of a 38 MB video transferred 15 MB.
