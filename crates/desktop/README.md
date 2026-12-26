# hyve-desktop

The Hyve window. State lives in `Hyve`; each screen area is a module that adds methods to it.

| Folder | Holds |
| --- | --- |
| `shell/` | The window: sidebars, toolbar, window buttons, menus, blurred popup windows, dialogs, messages, theme and tray |
| `gallery/` | Layout on screen, tiles, pointer, selection, drag, import, thumbnails |
| `folders/` | Folder cards |
| `inspector/` | The right sidebar |
| `search/` | Page and search state, filter bar |
| `preview/` | Picture preview, video controls, hover playback |
| `shortcuts/` | Every command and the keys that start it |
| `settings/` | One file per page |

`startup.rs` opens the app; `benchmark.rs` measures frame times.

## Run

```
bash scripts/cargo.sh run -p hyve-desktop -- --sample 120
```

| Option | Effect |
| --- | --- |
| `--minimized` | Start in the tray |
| `--sample <count>` | Fill an empty library with generated pictures |
| `--benchmark <file>` | Measure frame times, write them, quit |
| `--import-r2-env <file>` | Store R2 keys from an env file in Credential Manager, then exit |

Set `HYVE_DATA_DIR` to keep experiments away from the real library.

The `driver` feature lets tests drive the running app. The installer is built without it.

```
bash scripts/cargo.sh test -p hyve-desktop --features driver --test running
```

These open real windows without moving the pointer. Screenshots of both themes and, with `ffmpeg`, recordings of the movements go to `target/driver` (or `HYVE_SHOTS`). CI does not run them.

Not here: rules that can be tested without a window; those belong in the other crates.
