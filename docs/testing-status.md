# Testing status, 0.1.0 (2026-12-26)

## Tested

| What | How |
| --- | --- |
| Domain, database, layout, storage, media, app, API | `cargo test --workspace` (144 tests including UI tests) |
| Window behaviour: keys, drag and drop, folders, filters, preview, video, settings, inspector | `#[gpui_kit::test]` UI tests |
| Full flows on `hyve.exe`, light and dark screenshots, animation recordings | `tests/running.rs` with the `driver` feature |
| R2 upload, download, streaming, video | `tests/real_r2.rs` against the real bucket, under `desktop-test/` |
| Browser extension | 3 unit and 7 Chromium tests; by hand in Edge on X (photo, 720p and 4K video), and on Threads without sign-in |
| Installer | `scripts/test-msi.sh`: install, Start menu shortcut, uninstall, user data kept |
| Installed build | Opens the real library with its 3 items; no upload left pending; no warning in the log |
| Secrets | The R2 values from the source env file appear in no repo file, the MSI, or `hyve.exe` |

## Not tested

- Playing a video, and the R2 status in Settings, in the installed build: physical input did not reach its window.
- CI and release workflows: never run on GitHub.
- Translucency blur, smoothness and video sound: not judged by eye or ear.
- Dragging files from Explorer, 144 Hz frame pacing, the colour picker and preview backdrop by eye.
- The extension in Chrome itself; Instagram images; TikTok. Instagram Reels cannot be saved.

## Known gaps

- No licence is chosen; one is needed before a release.
- Uninstall leaves the "open with Windows" registry entry if it was turned on.
- The update check reports "no release published" while the repository is private.
- A quoted post's video may be saved along with the quoting post (unverified).
- Saving from X relies on X's page markup as of 2026-12-26.
