# Media

## Formats

PNG, JPEG, GIF, WebP, AVIF, SVG, and MP4. The kind is read from the content, not only the extension. HEIC and QuickTime are refused.

## On import

- A BLAKE3 hash of the content, so the same file is stored once.
- A 640 px thumbnail.
- Up to five palette colors with their share, used by the color filter.
- Size, duration, and the date taken from EXIF.

## Rotate and flip

Only the orientation is stored. The original is never rewritten; Export writes a turned copy. GIF and MP4 are exported unturned.

## Video

`hyve-player` uses the Media Foundation media engine. The preview has play, seek with buffered ranges, volume, and mute. In the gallery a video plays muted while the pointer rests on it.

Tested with an H.264 and AAC clip: playing, pausing, and seeking. Sound has not been checked by ear.
