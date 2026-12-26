# Decisions

Choices made while building, where the plan did not settle them or had to bend.

## Release and repository

| Chosen | Instead of | Why | To change |
| --- | --- | --- | --- |
| The MSI installs for the current user, into `%LOCALAPPDATA%\Programs\Hyve` | Per machine, as Brief does | No administrator prompt to install, upgrade, or remove | `Scope` and the folders in `installer/windows/Hyve.wxs`; installed users must uninstall first |
| The MSI has no dialogs, only Windows' progress bar | The WiX install wizard | The wizard needs a license page, and no license is chosen | Add `LICENSE`, then `ui:WixUI` in `Hyve.wxs` and the UI extension in `package-msi.sh` |
| The C runtime is linked into `hyve.exe` | Requiring the Visual C++ redistributable | Runs on a fresh Windows | Delete `.cargo/config.toml` |
| The installer is not signed | Signing | There is no certificate | Sign `hyve.exe` and the MSI in `package-msi.sh` |
| "Open at login" is not removed by uninstalling | A custom installer action | The leftover entry points at nothing and does no harm | Turn the setting off before uninstalling, or add the action |
| Work happens on branch `tahap-1` | Committing to `main` | Review before it lands | Merge it |

## Toolchain and libraries

| Chosen | Instead of | Why | To change |
| --- | --- | --- | --- |
| Rust 1.100.1 | 1.99 | GPUI's macros do not build on 1.99 | `scripts/shell-common.sh`, `rust-version`, `ci.yml` |
| GPUI Kit 1.1.0, complete Lucide icon set | The default icon set | It lacks icons Hyve needs | `AllAssets` in `startup.rs` |
| Windows Media Foundation for video | FFmpeg or GStreamer | GPU decoding and sound without shipping codecs | Replace `crates/player` |
| `avif-decode` with `rav1d` | The Windows AVIF extension | No system decoder needed; building needs NASM | `crates/media` |

## Interface

| Chosen | Instead of | Why | To change |
| --- | --- | --- | --- |
| Menus and the view popover are separate blurred windows; in-window when transparency is off | Drawn inside the window, nearly opaque | Review 1, item 2: GPUI cannot blur behind an element, but Windows can blur behind a window | `crates/desktop/src/shell/glass.rs`, `crates/platform/src/popup.rs` |
| Color filter has 18 swatches plus the component color picker, with one fixed tolerance | A tolerance slider | The plan asks for tolerance, not for a control; one value behaves predictably | `SIMILAR_DISTANCE` in `core/src/color.rs` |
| The preview is black in both themes | A blurred copy of the picture behind it | Review 1, item 4 | `scrim` in `crates/ui/src/theme.rs` |
| "Check for updates" asks GitHub for the latest release, only on click; nothing is downloaded | Checking at start, or only linking to the page | No background network use; while the repository is private GitHub answers 404 and Hyve says no release is published | `crates/app/src/updates.rs` |
| Hyve's own menu | GPUI Kit's menu | Checkmarks, color swatches, and shortcut hints | `shell/menu.rs` |
| Keys matched against `core::shortcuts` | GPUI's keymap | Rebinding and clashes live in one place | `shortcuts/keys.rs` |
| Solid sidebars over one background | Windows acrylic behind the sidebars | Review 1, items 3 and 16: the area behind the sidebar must match the content area | `theme.rs` |
| The item spring lives in `hyve-layout`; other durations in `ui/src/motion.rs` | Every number in `ui` | `layout` has no dependencies and owns the spring | `POSITION_RATE` in `layout/src/motion.rs` |
| A workaround re-sends the drag position when files enter just after typing | Waiting for a GPUI fix | GPUI 0.3 ignores hover after a key press, so such a drop was silently lost | `wake_pointer` in `gallery/import.rs`; remove after a GPUI update if `tests/drop.rs` still passes without it |
| Segoe UI | A bundled font | Already on Windows | `theme.rs` |

## Data and media

| Chosen | Instead of | Why | To change |
| --- | --- | --- | --- |
| One 640 px thumbnail for every tile size | A second, sharper copy | Less disk and work; large tiles look softer on high-DPI screens | `THUMBNAIL_SIDE` in `crates/app/src/files.rs` |
| Up to 384 MB of thumbnails on the GPU | No limit | Bounded memory on a laptop | `BUDGET_BYTES` in `gallery/thumbnails.rs` |
| Filters in memory, text search in SQLite | Everything in SQL | Instant filtering at this size | `crates/core` and `crates/db` |
| Undoing an import moves the items to Trash | Deleting them | Nothing is lost by pressing Ctrl+Z | `crates/app` history |
| Deleting forever clears those items' undo history | Keeping deleted files around | "Forever" means the files go | `crates/app` |
| Up to five palette colors | More | Enough for the color filter | `COLORS` in `crates/media/src/palette.rs` |
| Stored R2 keys are tied to the data folder | One entry for every folder | A test library never touches the real bucket | `crates/platform/src/credentials.rs` |

## Measurements

Phase 0, release build without the driver, 5,000 items, 1920×1080 panel running at 60 Hz (26 December 2026):

| Phase | Frame work p95 / p99 / max (ms) | Time between frames p95 (ms) |
| --- | --- | --- |
| Resizing items | 4.0 / 19.8 / 61.9 | 18.4 |
| Dragging the sidebar | 5.1 / 5.5 / 5.9 | 18.1 |
| Scrolling | 4.6 / 5.2 / 5.6 | 18.1 |

- "95% of frames under 16.7 ms" is judged on frame work. At 60 Hz the time between frames sits at 16.7 ms by definition, so it only shows whether a refresh was missed.
- Resizing 5,000 items has rare slow frames: 6 of 358 were over 16.7 ms.
- The display did not run at 144 Hz, so smoothness at 144 Hz is not measured.
- A local MP4 plays, pauses, and seeks. Its sound has not been checked by ear.

## Browser extension

| Chosen | Instead of | Why | To change |
| --- | --- | --- | --- |
| Local API on `127.0.0.1:47813` with a 256-bit pairing code; web origins and other host names are refused | Native messaging | One code to paste, and no registry entries for the installer | `crates/api`, `extension/background.js` |
| The extension downloads the file and sends the bytes | Hyve downloading from the address | The browser is signed in; Hyve is not | `extension/background.js` |
| On X, photos and text come from the page and a video's file address from the page's React props | Reading X's network answers, X's embed endpoint (answered 403 on this laptop), a download tool | X's current page sends its first posts inside the page itself; no extra requests and no account keys. A change on X's side can break it | `extension/x-content.js`, `extension/x-page.js` |
| Only X's current web client is read | Also the older `data-testid` markup | The older client was not served to this account, so it could not be tested | `extension/x-content.js` |
| The X button saves to Inbox in one click; folder and tags are chosen from the right-click panel | A panel on every click | Saving a post is the common case | `extension/x-content.js` |
| A post without a picture or video is not saved | Saving its text alone | Every item in Hyve is a file | `extension/x-content.js` |
| Right click on a page saves a picture of the visible part; on a link, its file or preview image | Saving web pages | Hyve keeps pictures and videos | `saveTarget` in `extension/background.js` |
| Instagram, TikTok, and Threads use the right-click panel, with the link of the post around the picture | A save button on each site | One path that needs no knowledge of each site's markup | `describe` in `extension/content.js` |
| Embed Geist and Hyve's own filled icons in `hyve-ui` | Segoe UI and Lucide outlines | The design system names Geist, and outline icons looked weak. Geist is OFL; its license is beside the files. | `crates/ui/assets`, `crates/ui/src/assets.rs` |
| Own `Slider` element | GPUI Kit's slider | One look for size, spacing, video position and volume. | `crates/ui/src/slider.rs` |
| Floating bars are solid, with a border and shadow | Glass look in a separate window per bar | GPUI cannot blur behind an element; a window per bar would lag behind resizing and take focus | `shell/toolbar.rs` `floating_bar` |
| Items have a rating, 0 to 5 | Leave ratings out | The review asks for a Rating filter, column and sidebar row | schema migration 2 |
| Interface size changes the window's scale, by sending it the DPI change message | Multiplying every size in the code | All sizes, icons and popups follow with no change to them; GPUI has no zoom setting | `crates/platform/src/zoom.rs` |
| A move reads every copy back and compares the bytes | Compare sizes only | Old files can be deleted afterwards, so the check must be certain. It downloads each file once from the new storage. | `crates/storage/src/lib.rs` `copy_verified` |
