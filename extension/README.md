# Save to Hyve

The browser extension for Edge and Chrome (Manifest V3, no build step). It sends files to Hyve on this computer only.

## Install

1. Open `edge://extensions` or `chrome://extensions` and turn on Developer mode.
2. Load unpacked and choose this folder.
3. In Hyve: Settings, General, Copy pairing code. Paste it in the extension options.

## What it saves

- On X, the button on a post saves every photo and video with the text, account, link, and post time.
- Right click, then "Save to Hyve…", chooses a folder and tags, for an image or video, a link (its file or preview image), or the page (a picture of what is visible).
- A post without media is not saved: Hyve keeps files.

The X button reads X's page markup as it was on 2026-12-26. When X changes it, `x-content.js` and `x-page.js` need the change.

## Files

`background.js` (API and downloads), `content.js` (right-click panel), `x-page.js` and `x-content.js` (X), `options.*` (pairing).

## Tried on real sites (2026-12-26)

| Site | Result |
| --- | --- |
| X, signed in, Edge | A photo post and video posts (720p and 4K) saved with text, account, link, and post time |
| Threads, not signed in | A post's video saved with the post link. Its name is the file name on the server |
| Instagram, not signed in | A Reel is streamed in pieces, so the panel says it cannot be saved. Images were not tried |
| TikTok | A profile showed no posts without signing in, so nothing was tried |

Chrome itself was not tried; the automated tests run in Playwright's Chromium.

## Test

```sh
bun install
bun run test
```

The test loads the extension in Chromium against the real local API with a stand-in X page.
