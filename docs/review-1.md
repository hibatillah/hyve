# Review round 1 checklist (2026-12-26)

Source: https://claude.ai/artifact/H1FrQvx38rVLnB6y3B9Km8. Status: todo, done, not done, blocked.

| # | Item | Status | Note |
| --- | --- | --- | --- |
| 1 | Window buttons: minimize, close, maximize work on one click | done | Cause: buttons did not occlude the drag strip under them; hit-test test added |
| 2 | Context menu and view popover truly blur what is behind | done | Real acrylic blur: each popup is its own window. Elements inside the main window cannot blur |
| 3 | Light theme: same background behind sidebar and content | done | Both solid; sidebars no longer show the desktop through |
| 4 | Preview overlay always black | done | Solid black; the blurred copy of the picture is gone |
| 5 | SOOTY sidebar sizes, through the design system | done | Rows and controls 32 px, text 14 px, icons 16 px, from `crates/ui/src/size.rs`. Matches SOOTY at 125% scale. |
| 6 | Follows the Hibatillah design system | done | Geist embedded, neutral palette, blue-600 accent, radius 14/10/6, 32 px controls. The design only partly followed Hibatillah (zinc, not neutral). Two kept differences: icon buttons stay without fill as in SOOTY; light muted text is neutral-600 because neutral-500 is under 4.5:1 on the content background. |
| 7 | Shared components; one custom slider | done | Shared `Slider`, `segmented`/`segment`, `switch`; used by the view popover, settings and video controls. |
| 8 | Better icons; sidebar icons filled and softly shaded | done | Own filled two-tone icons for sidebar, filter, date, settings. |
| 9 | Scrollbar hidden unless pointer is on its strip | done | Hidden until the pointer is on its 14 px strip or dragging. Checked with driver screenshots. |
| 10 | New app logo (masonry) | done | Close crop of a masonry grid; app, installer and extension icons redrawn. |
| 11 | Left sidebar collapses like the right | todo | |
| 12 | Sidebars slide in from their window edge | todo | |
| 13 | Both sidebars: right one's current minimum width | todo | |
| 14 | Maximum width: right 90%, left 80% of current | todo | |
| 15 | No sidebar borders; thin smooth shadow | todo | |
| 16 | Dark sidebar neutral-900 | todo | |
| 17 | Window-edge padding one Tailwind step smaller | todo | |
| 18 | Top buttons: collapse, settings, add | todo | |
| 19 | Recently used page with hover fan preview | todo | |
| 20 | Recently added hover preview on Inbox or All, with reason | todo | |
| 21 | Folders and Tags expandable; label opens page; chevron and plus on hover | todo | |
| 22 | Folder look from Hyve Web | todo | |
| 23 | Tag manager needed? | todo | |
| 24 | Does SOOTY's duplicates use AI? | todo | |
| 25 | No Unsorted item | todo | |
| 26 | Remove back and next; search stays left | todo | |
| 27 | No header; pictures scroll to the top; two floating bars | todo | |
| 28 | Propose a look for the bars and show it | todo | |
| 29 | Filters inside the right bar, second bar only if too long; icons | todo | |
| 30 | Search input as tall as other inputs | todo | |
| 31 | View popover like SOOTY: previews, sliders, Fill/Fit, sort, info pills, translucent | todo | |
| 32 | Grid tile colour dots overlap | todo | |
| 33 | List: table header, relative added date with tooltip | todo | |
| 34 | Context menu: four square actions, larger | todo | |
| 35 | Preview zoom-out limited to 1-2 wheel steps | todo | |
| 36 | Animated empty states with tilted card stack, Trash too | todo | |
| 37 | Inspector order like SOOTY | todo | |
| 38 | Palette: overlapping circles, hex and percentage on hover | todo | |
| 39 | Plain text and chips in one card; inputs on click | todo | |
| 40 | Name focus outline does not cover the next line | todo | |
| 41 | Nothing selected: SOOTY-like library summary | todo | |
| 42 | Settings window larger, sidebar-size items, search | todo | |
| 43 | Settings pages in section cards with divided rows | todo | |
| 44 | Settings dark: black content, neutral-900 sidebar | todo | |
| 45 | Appearance: theme pictures, accent ring, corner drawings, interface size | todo | |
| 46 | Browsing: picture view picker and live preview | todo | |
| 47 | Shortcuts grouped | todo | |
| 48 | About in sections | todo | |
| 49 | Storage wording for any S3-compatible storage | todo | |
| 50 | Status highlighted on the title row | todo | |
| 51 | Connected/Disconnect buttons; "Synchronize"; clearer texts | todo | |
| 52 | Move storage: copy, verify, then switch; old files kept until asked | todo | |
| 53 | Disconnect only stops syncing; offers download first | todo | |

Keep as is: System theme option, Space preview, Ctrl+scroll grid, zooming in, size and spacing options, context menu text.
