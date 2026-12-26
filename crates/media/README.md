# hyve-media

Reads media files: PNG, JPEG, GIF, WebP, AVIF, SVG, and MP4.

- `detect`, `inspect`: kind, size, palette, metadata, content hash.
- `decode`, `decode_frames`: pixels for thumbnails, preview, and animation.
- `export`, `orient`: write a turned or flipped copy without changing the original.
- `write_sample`: generated pictures for tests and `--sample`.

Video frames come from Windows Media Foundation. Depends on `hyve-core`. Test: `bash scripts/cargo.sh test -p hyve-media`.

Not here: playing video (that is `player`) or storing anything.
