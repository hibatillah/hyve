# Hyve

A Windows app for keeping the pictures and videos you want to find again. Built in Rust with GPUI.

- Grid, Masonry, and List, with folders, tags, search, and filters.
- Preview for pictures, players for video.
- Files can live in any S3-compatible storage, such as Cloudflare R2, with a local cache.
- Light and dark themes, floating sidebars, rebindable shortcuts.
- A [browser extension](extension) for Edge and Chrome that saves images, videos, and X posts.

Not in this version: AI, MCP, import from other apps, libraries, plugins, notifications, and a language choice.

## Run

Needs Windows 11, Rust 1.100.1 (MSVC), and [NASM](https://www.nasm.us).

```
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc
bash scripts/cargo.sh run -p hyve-desktop -- --sample 120
```

Set `HYVE_DATA_DIR` to try things without touching your real library.

## Crates

| Crate | Job |
| --- | --- |
| [`core`](crates/core) | Types and rules |
| [`db`](crates/db) | SQLite |
| [`storage`](crates/storage) | Original files, R2, cache |
| [`media`](crates/media) | Reading picture and video files |
| [`player`](crates/player) | Video playback |
| [`layout`](crates/layout) | Positions and movement of items |
| [`app`](crates/app) | What Hyve does, without a window |
| [`platform`](crates/platform) | Windows specifics |
| [`ui`](crates/ui) | Theme and shared parts |
| [`api`](crates/api) | The local API for the browser extension |
| [`desktop`](crates/desktop) | `hyve.exe` |

## Docs

[Architecture](docs/architecture.md) · [Data](docs/data.md) · [Gallery](docs/gallery.md) · [Storage](docs/storage.md) · [Media](docs/media.md) · [Shortcuts](docs/shortcuts.md) · [Release](docs/release.md) · [Decisions](docs/decisions.md) · [Contributing](CONTRIBUTING.md)

No license has been chosen yet.
