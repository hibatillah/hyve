# hyve-ui

Look and feel shared by every screen.

| Module | Holds |
| --- | --- |
| `theme` | `Tokens`: colors and corners for light, dark, and translucent |
| `motion` | Animation timings and easing |
| `images` | Decoded pictures with a memory budget |
| `widgets` | Icon button, row, chip, button, heading |
| `format` | Sizes, durations, and dates as text |

Depends on `hyve-core` and GPUI Kit. Test: `bash scripts/cargo.sh test -p hyve-ui`.

Not here: screens or app state.
