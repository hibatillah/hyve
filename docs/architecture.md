# Architecture

## Crates

```
desktop ──> ui ──> core
   │ ├────> app ──> db, storage, media, platform ──> core
   │ ├────> api ──> app, core, platform
   │ ├────> layout
   │ └────> player
```

`layout` and `player` use no other Hyve crate. Only `ui` and `desktop` use GPUI.

## State

`hyve_app::App` owns the database, the storage, the in-memory library, settings, and undo history. It has no GPUI and is changed only from the UI thread.

`hyve_desktop::Hyve` owns one `App` and everything about the screen. Each folder under `crates/desktop/src` adds methods to it.

## Threads

| Thread | Work |
| --- | --- |
| UI | Every change to `App`, layout, drawing |
| GPUI background pool | Decoding, thumbnails, reading files to import, export, checking R2 |
| `hyve-sync` | Uploads, the queue retry every 60 seconds, trimming the cache |
| Media Foundation | Video decoding and sound |
| `hyve-api` | Receives saves from the browser extension and reads their files |

Background work returns a value; the UI thread applies it. The API hands the UI thread a `Job` for anything that touches `App`. Jobs that need `App` data are built on the UI thread and run elsewhere.

## One edit

1. A key, menu, or button calls `Hyve::run` with a `Command`, or an `App` method.
2. `App` writes to SQLite and the library, and returns a `Change`.
3. `Hyve::apply` records it for undo, shows the message, and calls `changed`.
4. `changed` rebuilds the visible list; the gallery lays out and animates to it.
