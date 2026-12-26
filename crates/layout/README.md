# hyve-layout

Where items go in Grid, Masonry, and List, and how they move there. Plain numbers, no GPUI.

- `Layout`: positions for a list of aspect ratios, hit testing, visible range, arrow-key neighbors.
- `Motion`: eases every item from its old place to its new one, so nothing jumps.

Depends on no other crate. Test: `bash scripts/cargo.sh test -p hyve-layout`.

Not here: drawing, scrolling, or input.
