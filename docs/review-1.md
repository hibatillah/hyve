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
| 11 | Left sidebar collapses like the right | done | Collapse button at the top of the left sidebar; Ctrl+B; a button in the toolbar brings it back. |
| 12 | Sidebars slide in from their window edge | done | Both sidebars slide in and out over 240 ms. Off when animations are off. |
| 13 | Both sidebars: right one's current minimum width | done | Both minimums are 260 px. |
| 14 | Maximum width: right 90%, left 80% of current | done | Right 396 px (90% of 440), left 288 px (80% of 360). The left range is now 260 to 288. |
| 15 | No sidebar borders; thin smooth shadow | done | Borders replaced by a soft shadow. |
| 16 | Dark sidebar neutral-900 | done | Dark sidebars are neutral-900 over black. |
| 17 | Window-edge padding one Tailwind step smaller | done | Edge padding 8 px to 6 px (Tailwind 2 to 1.5). Please check it again. |
| 18 | Top buttons: collapse, settings, add | done | Collapse, Settings, Add, in that order. Add left the toolbar. |
| 19 | Recently used page with hover fan preview | done | Recently used row and page (opened or previewed, latest first); a fan of three pictures on hover. |
| 20 | Recently added hover preview on Inbox or All, with reason | done | Put on All: it holds every new item, including those added straight into a folder, which Inbox misses. |
| 21 | Folders and Tags expandable; label opens page; chevron and plus on hover | done | Tags match Folders; label opens the page; chevron and plus show on hover; New tag added. |
| 22 | Folder look from Hyve Web | done | Folder card follows Hyve Web: tab, three peeking pictures that rise on hover, front panel. No frosted blur (GPUI cannot blur inside a window). |
| 23 | Tag manager needed? | done | Answer: no separate tag manager needed. The Tags page and right click create, rename, and delete. SOOTY's extra is merge, groups, and aliases; add merge if duplicate tags appear. |
| 24 | Does SOOTY's duplicates use AI? | done | Answer: yes. SOOTY breakdown section 9 lists duplicates with AI, on a local SigLIP 2 model (about 1.5 GB). Nothing built. |
| 25 | No Unsorted item | done | Hyve has no Unsorted entry. |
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
