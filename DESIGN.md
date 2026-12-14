# Design System: Hyve

**Project ID:** none. This file is drawn from the shipped web app (`apps/web/src/app/globals.css`, shadcn
base-nova components, `src/components/library/`) and the Hyve design canvas. There is no Stitch project.

## 1. Visual Theme & Atmosphere

Quiet, gallery-first and utilitarian. The saved images are the only loud thing on screen. The interface
around them is neutral grey and white, with one saturated blue kept for actions and the current
selection. Density is medium-high: tiles sit close together (8 px gaps) so that a screen shows many
saved posts at once, like a pinboard. The chrome is sparse. It has a light sidebar, a soft grey canvas
behind the gallery, and thin hairline rings instead of heavy borders. Light and dark themes follow the
system setting and keep the same structure. Only the values change.

## 2. Color Palette & Roles

Light theme:

- **Clear Signal Blue** (#155DFC): primary buttons (Add link, Save), the active nav item, the
  selected-tile ring and focus outlines. It is the only saturated color, so it always means "act here"
  or "this one".
- **Blue Wash** (#155DFC at 9% opacity): background of a selected row or chip.
- **Ink Black** (#0A0A0A): body text, headings and icons.
- **Paper White** (#FFFFFF): surfaces such as the sidebar, tiles, cards, dialogs and the details panel.
- **Gallery Grey** (#F5F5F5): the content canvas behind the gallery, plus secondary buttons and muted
  fills. Its low contrast against white lets tiles float without shadows.
- **Near-White Page** (#FCFCFC): the page background outside the library layout, such as sign-in.
- **Hairline Grey** (#E5E5E5): borders, dividers and input strokes.
- **Quiet Grey Text** (#737373): secondary text such as hosts, dates, counts and helper text.
- **Focus Grey** (#A1A1A1): the neutral focus ring on inputs.
- **Alarm Red** (#E7000B): destructive actions (Delete item, Delete folder), shown as red text on a
  10% red wash rather than a solid red block, so deletion is clear without shouting.

Dark theme:

- **Night Canvas** (#0A0A0A) for the content area and **Charcoal Surface** (#171717) for the sidebar,
  tiles and dialogs.
- **Raised Charcoal** (#262626) for muted fills and secondary buttons.
- **Sky Signal Blue** (#51A2FF) replaces Clear Signal Blue. It is lighter, so it stays readable on dark
  surfaces. The selection wash is 16%.
- **Soft Coral Red** (#FF6467) for destructive actions.
- **White at 10–15%** for borders and input strokes.

## 3. Typography Rules

- **Geist** (sans) for all interface text. Page titles are 20 px, semibold, with slightly tightened
  tracking. Section labels and dialog titles are semibold at 14–16 px. Body and form text is regular
  at 14 px.
- **Geist Mono** for metadata that is read like data, such as item counts, hosts, dates and tag counts
  in the sidebar. These always use tabular numerals so counts line up.
- Text weight carries the hierarchy; color stays Ink Black, and secondary information steps down to
  Quiet Grey instead of getting smaller.

## 4. Component Stylings

- **Buttons:** subtly rounded corners (10 px), 32 px tall by default. Primary buttons are Clear Signal
  Blue with white text. Secondary buttons are Gallery Grey. Outline buttons have a hairline border.
  Ghost buttons have no fill until you hover. Destructive buttons are red text on a pale red wash. A
  press nudges the button down 1 px.
- **Gallery tiles:** subtly rounded (10 px), white, with no shadow. A 6% ink ring outlines each tile and
  darkens to 18% on hover. A selected tile gets a 2 px Clear Signal Blue ring. The image fills the full
  width at its natural ratio. A "Details" button fades in at the top-right corner on hover or keyboard
  focus. A link with no image becomes a text card that shows the host in mono, the title, and a short
  excerpt.
- **Cards (folders page):** generously rounded (14 px), white, with a hairline ring. The Inbox card
  uses a dashed border and no fill to show that it is not a real folder.
- **Details panel:** a white, generously rounded panel that sticks to the right of the gallery on wide
  screens and becomes a slide-in sheet on phones.
- **Tags:** small pill badges in Gallery Grey with an inline × button. Filter chips use the button
  styles: grey when off, blue when on, with a mono count.
- **Inputs/Forms:** 32 px tall, a hairline Hairline Grey stroke, a transparent fill, and subtly rounded
  corners. Focus adds a soft 3 px grey ring. Errors turn the stroke and ring red. Labels sit above
  fields, with helper text below in Quiet Grey.
- **Dialogs:** a centered white panel with generous rounding, a dimmed backdrop, the title and a
  one-line explanation at the top, and actions bottom-right. A destructive option sits bottom-left.

## 5. Layout Principles

- **Two columns:** a 256 px sidebar (brand, Add link, navigation with counts, folders, tags, account)
  and the content area on Gallery Grey. On phones the sidebar becomes a drawer.
- **Gallery:** a masonry grid. Each column is at least 210 px wide, with up to six columns and 8 px
  gaps. Each tile goes into the shortest column so loading more never reshuffles tiles above.
- **Spacing:** a 4 px base. Content padding is 20 px on the sides and 16 px at the top. Page sections
  are 16 px apart.
- **Consistent page header:** every page opens with the title (and a mono count) on the left, and the
  page's main action on the right.
- **Calm empty states:** a dashed, rounded box with one sentence that says what to do next.

## 6. Motion

Motion is quiet and only explains where things come from. Curves live in `apps/web/src/lib/motion.ts`; component animation uses the `motion` library and page changes use React's `<ViewTransition>`.

- **Details panel:** slides in from the right edge (300 ms, drawer curve `cubic-bezier(0.32, 0.72, 0, 1)`) and leaves the same way, faster (200 ms, strong ease-out `cubic-bezier(0.23, 1, 0.32, 1)`).
- **Gallery reflow:** when the panel opens or closes, every tile glides to its new column on the same 300 ms drawer curve, so the gallery and panel move as one.
- **Tile press:** a tile shrinks to 98% while pressed (150 ms, strong ease-out).
- **Page changes:** the old page fades out in 120 ms; the new one fades in and rises 6 px over 220 ms. The sidebar never moves.
- **Never animated:** switching items while the panel is open, because it happens many times in a row.
- **Reduced motion:** movement is dropped and only fades remain.
