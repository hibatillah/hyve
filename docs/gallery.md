# Gallery

## Layout

`hyve-layout` turns a list of width-to-height ratios into rectangles for Grid, Masonry, or List. It knows nothing about GPUI, so it is tested with plain numbers.

## Only what is on screen

Positions are computed for every item, but tiles and thumbnails are built only for those in the visible band plus a margin.

## Movement

Every item has a critically damped spring for its rectangle (`hyve_layout::Motion`). A new layout only changes the targets, so a move can be redirected at any moment without restarting. Items that leave fade out. An item that would travel more than 1.5 screens does not fly: it fades out where it was, or fades in where it lands.

When a sidebar or the filter bar appears, the tiles stay where they are on screen and glide to the new layout. A dragged sidebar edge is followed directly.

When the size or the width changes, the item near the top of the view stays in place.

Animation is off when turned off in Settings or in Windows.

## Thumbnails

640 px, made on import. Up to eight load at once in the background. The GPU copies are kept within 384 MB, oldest first out.

## Measured

See [decisions](decisions.md#measurements).
