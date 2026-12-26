//! The left sidebar: Inbox, All, Folders, Tags, and Trash. Folders and tags take dropped items.

use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

use gpui_kit::{
    AnyElement, ClickEvent, Context, DragMoveEvent, ExternalPaths, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, WindowControlArea,
    base::TestSupportExt, div, img, prelude::FluentBuilder, px,
};
use hyve_core::{Destination, FolderId, TagId, View, library::Counts, shortcuts::Command};
use hyve_ui::{Tokens, icon, motion, widgets};

use crate::{
    Hyve,
    folders::PAD,
    gallery::drag::{DraggedItems, Target},
    search::browse::Page,
    shell::menu::{Choice, Entry},
    shell::{GAP, Metrics},
};

/// Numbers shown in the sidebar, worked out only when the library changes.
#[derive(Default)]
pub(crate) struct Stats {
    counts: Option<Counts>,
    folders: HashMap<FolderId, usize>,
    tags: HashMap<TagId, usize>,
}

#[derive(Default)]
pub(crate) struct SidebarState {
    pub collapsed: HashSet<FolderId>,
    /// The whole Folders or Tags list is folded away.
    folders_closed: bool,
    tags_closed: bool,
    pub stats: Stats,
    /// A closed folder under a drag, and since when.
    spring: Option<(FolderId, Instant)>,
}

impl Hyve {
    pub(crate) fn refresh_stats(&mut self) {
        let library = self.app.library();
        self.sidebar.stats = Stats {
            counts: Some(library.counts()),
            folders: library.folder_counts(self.app.settings().include_subfolders),
            tags: library.tag_counts(),
        };
    }

    fn drop_row(
        &self,
        row: Stateful<gpui_kit::Div>,
        target: Target,
        destination: Option<Destination>,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let tokens = Tokens::get(cx);
        let row = row.drag_over::<DraggedItems>(move |style, _, _, _| style.bg(tokens.accent_soft)).on_drop(
            cx.listener(move |this, items: &DraggedItems, window, cx| {
                cx.stop_propagation();
                this.drop_items(&items.0, target, window, cx);
            }),
        );
        match destination {
            Some(destination) => row
                .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(tokens.accent_soft))
                .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
                    cx.stop_propagation();
                    this.import_paths(paths.paths().to_vec(), destination, window, cx);
                })),
            None => row,
        }
    }

    /// Opens a closed folder that a drag rests on.
    fn spring_open(&mut self, folder: FolderId, inside: bool, cx: &mut Context<Self>) {
        let resting = self.sidebar.spring.filter(|(other, _)| *other == folder);
        match (inside, resting) {
            (true, None) => {
                // The start time tells this rest apart from a later one on the same folder.
                let started = Instant::now();
                self.sidebar.spring = Some((folder, started));
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(motion::SPRING_OPEN).await;
                    let _ = this.update(cx, |this, cx| {
                        let rested = this.sidebar.spring == Some((folder, started));
                        if rested && cx.has_active_drag() {
                            this.sidebar.collapsed.remove(&folder);
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
            (false, Some(_)) => self.sidebar.spring = None,
            _ => {}
        }
    }

    fn nav_row(
        &self,
        id: impl Into<gpui_kit::ElementId>,
        name: &'static str,
        label: SharedString,
        count: Option<usize>,
        view: View,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let tokens = Tokens::get(cx);
        widgets::row(id, self.browse.page == Page::Items(view), cx)
            .aria_label(label.clone())
            .child(icon(name, 14.0).text_color(tokens.muted))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .when_some(count.filter(|count| *count > 0), |row, count| {
                row.child(
                    div()
                        .flex_none()
                        .text_size(px(hyve_ui::size::TEXT_SMALL))
                        .text_color(tokens.muted)
                        .child(count.to_string()),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Items(view), cx)))
    }

    fn folder_row(
        &self,
        folder: FolderId,
        name: String,
        depth: usize,
        has_children: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::get(cx);
        let id = folder.0 as u64;
        let open = !self.sidebar.collapsed.contains(&folder);
        let view = View::Folder(folder);
        let count = self.sidebar.stats.folders.get(&folder).copied().unwrap_or(0);
        let chevron = div().id(("chevron", id)).w(px(12.0)).flex_none().when(has_children, |slot| {
            slot.child(icon(if open { "chevron-down" } else { "chevron-right" }, 12.0).text_color(tokens.muted))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if !this.sidebar.collapsed.remove(&folder) {
                        this.sidebar.collapsed.insert(folder);
                    }
                    cx.notify();
                }))
        });
        let chevron = chevron.test_support();
        let row = widgets::row(("folder", id), self.browse.page == Page::Items(view), cx)
            .gap(px(6.0))
            .pl(px(4.0 + depth as f32 * 16.0))
            .aria_label(SharedString::from(name.clone()))
            .child(chevron)
            .child(icon("folder", 14.0).text_color(tokens.muted))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .when(count > 0, |row| {
                row.child(
                    div()
                        .flex_none()
                        .text_size(px(hyve_ui::size::TEXT_SMALL))
                        .text_color(tokens.muted)
                        .child(count.to_string()),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Items(view), cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let entries = this.folder_menu(folder);
                    this.open_menu(event.position, entries, cx);
                }),
            )
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedItems>, _, cx| {
                if has_children && this.sidebar.collapsed.contains(&folder) {
                    this.spring_open(folder, event.bounds.contains(&event.event.position), cx);
                }
            }));
        self.drop_row(row, Target::Folder(folder), Some(Destination::folder(folder)), cx)
            .test_support()
            .into_any_element()
    }

    pub(crate) fn folder_menu(&self, folder: FolderId) -> Vec<Entry> {
        let mut entries = vec![
            Entry::new("Open", Choice::OpenFolder(folder)).icon("folder-open"),
            Entry::new("Rename…", Choice::RenameFolder(folder)).icon("pencil"),
        ];
        if self.app.library().can_have_subfolder(folder) {
            entries.push(Entry::new("New subfolder…", Choice::NewSubfolder(folder)).icon("folder-plus"));
        }
        entries.push(Entry::separator());
        entries.push(Entry::new("Delete folder", Choice::DeleteFolder(folder)).icon("trash"));
        entries
    }

    /// Three small pictures fanned at the right end of a row, shown while the pointer is on it.
    fn fan(&mut self, view: View, group: &'static str, cx: &mut Context<Self>) -> AnyElement {
        const SIDE: f32 = 20.0;
        let ids = self.app.library().covers(view, 3);
        let pictures: Vec<AnyElement> = ids
            .into_iter()
            .zip([(10.0, 0), (20.0, -12), (0.0, 12)])
            .rev()
            .filter_map(|(id, (right, tilt))| {
                let image = self.cover(id, tilt, (SIDE as u32, SIDE as u32), cx)?;
                let canvas = img(image).size(px(SIDE + PAD * 2.0));
                Some(div().absolute().right(px(right - PAD)).top(px(-PAD)).child(canvas).into_any_element())
            })
            .collect();
        div()
            .absolute()
            .right_0()
            .top_0()
            .w(px(SIDE + 20.0))
            .h(px(SIDE))
            .opacity(0.0)
            .group_hover(group, |style| style.opacity(1.0))
            .children(pictures)
            .into_any_element()
    }

    /// A nav row whose right end shows its count, and a fan of its newest pictures under the pointer.
    fn preview_row(
        &mut self,
        id: &'static str,
        name: &'static str,
        label: &'static str,
        count: usize,
        view: View,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let tokens = Tokens::get(cx);
        let fan = self.fan(view, id, cx);
        self.nav_row(id, name, label.into(), None, view, cx).group(id).child(
            div()
                .relative()
                .flex_none()
                .min_w(px(40.0))
                .h(px(20.0))
                .flex()
                .items_center()
                .justify_end()
                .when(count > 0, |slot| {
                    slot.child(
                        div()
                            .text_size(px(hyve_ui::size::TEXT_SMALL))
                            .text_color(tokens.muted)
                            .group_hover(id, |style| style.opacity(0.0))
                            .child(count.to_string()),
                    )
                })
                .child(fan),
        )
    }

    /// "Folders" or "Tags": the label opens the page; the chevron and plus show under the pointer.
    fn section_heading(&self, section: Section, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let Section { id, label, page, closed, group, fold_id, add_id, add_label } = section;
        let small = |id: &'static str, name: &'static str, label: &'static str| {
            widgets::icon_button(id, name, label, false, cx)
                .size(px(20.0))
                .opacity(0.0)
                .group_hover(group, |style| style.opacity(1.0))
        };
        let fold = if closed { ("chevron-right", "Expand") } else { ("chevron-down", "Collapse") };
        let tags = page == Page::Tags;
        div()
            .id(id)
            .group(group)
            .h(px(hyve_ui::size::CONTROL))
            .mt(px(8.0))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.0))
            .px(px(8.0))
            .rounded(tokens.control_radius)
            .text_size(px(hyve_ui::size::TEXT_SMALL))
            .text_color(tokens.muted)
            .aria_label(label)
            .cursor_pointer()
            .when(self.browse.page == page, |heading| heading.bg(tokens.selected))
            .child(label)
            .child(
                small(fold_id, fold.0, fold.1)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        let closed =
                            if tags { &mut this.sidebar.tags_closed } else { &mut this.sidebar.folders_closed };
                        *closed = !*closed;
                        cx.notify();
                    }))
                    .test_support(),
            )
            .child(div().flex_1())
            .child(
                small(add_id, "plus", add_label)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if tags {
                            this.ask_new_tag(window, cx);
                        } else {
                            this.run(Command::NewFolder, window, cx);
                        }
                    }))
                    .test_support(),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.go(page, cx)))
            .test_support()
            .into_any_element()
    }

    pub(crate) fn tag_menu(&self, tag: TagId) -> Vec<Entry> {
        vec![
            Entry::new("Rename…", Choice::RenameTag(tag)).icon("pencil"),
            Entry::new("Delete tag", Choice::DeleteTag(tag)).icon("trash"),
        ]
    }

    pub(crate) fn render_sidebar(&mut self, metrics: &Metrics, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let counts = self.sidebar.stats.counts.as_ref();
        let (inbox, all, trash, recent) =
            counts.map_or((0, 0, 0, 0), |counts| (counts.inbox, counts.all, counts.trash, counts.recent));
        let can_add = self.browse.destination().is_ok();

        let mut folders = Vec::new();
        let library = self.app.library();
        let mut tree = Vec::new();
        for folder in library.children(None) {
            let children: Vec<_> =
                library.children(Some(folder.id)).map(|child| (child.id, child.name.clone())).collect();
            tree.push((folder.id, folder.name.clone(), children));
        }
        for (folder, name, children) in tree {
            folders.push(self.folder_row(folder, name, 0, !children.is_empty(), cx));
            if !self.sidebar.collapsed.contains(&folder) {
                for (child, name) in children {
                    folders.push(self.folder_row(child, name, 1, false, cx));
                }
            }
        }
        if self.sidebar.folders_closed {
            folders.clear();
        }
        let tags: Vec<(TagId, String)> = self.app.library().tags.iter().map(|tag| (tag.id, tag.name.clone())).collect();
        let tags: Vec<AnyElement> = tags
            .into_iter()
            .filter(|_| !self.sidebar.tags_closed)
            .map(|(tag, name)| {
                let count = self.sidebar.stats.tag_count(tag);
                let row = self
                    .nav_row(("tag", tag.0 as u64), "tag", name.into(), Some(count), View::Tag(tag), cx)
                    // Lines up with the folder rows, whose chevron slot comes first.
                    .gap(px(6.0))
                    .pl(px(22.0))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let entries = this.tag_menu(tag);
                            this.open_menu(event.position, entries, cx);
                        }),
                    );
                self.drop_row(row, Target::Tag(tag), Some(Destination::tag(tag)), cx).test_support().into_any_element()
            })
            .collect();

        let inbox_row = self
            .nav_row("nav-inbox", "inbox", "Inbox".into(), Some(inbox), View::Inbox, cx)
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(tokens.accent_soft))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                this.import_paths(paths.paths().to_vec(), Destination::default(), window, cx);
            }))
            .test_support();
        let all_row = self.preview_row("nav-all", "images", "All", all, View::All, cx).test_support();
        let recent_row =
            self.preview_row("nav-recent", "clock", "Recently used", recent, View::RecentlyUsed, cx).test_support();
        let trash_row = self.nav_row("nav-trash", "trash", "Trash".into(), Some(trash), View::Trash, cx);
        let trash_row = self.drop_row(trash_row, Target::Trash, None, cx).test_support();

        let folders_heading = self.section_heading(
            Section {
                id: "nav-folders",
                label: "Folders",
                page: Page::Folders,
                closed: self.sidebar.folders_closed,
                group: "folders-heading",
                fold_id: "fold-folders",
                add_id: "new-folder",
                add_label: "New folder",
            },
            cx,
        );
        let tags_heading = self.section_heading(
            Section {
                id: "nav-tags",
                label: "Tags",
                page: Page::Tags,
                closed: self.sidebar.tags_closed,
                group: "tags-heading",
                fold_id: "fold-tags",
                add_id: "new-tag",
                add_label: "New tag",
            },
            cx,
        );

        div()
            .id("sidebar")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.leave_field(window, cx)))
            .absolute()
            .left(px(GAP - metrics.left_offset))
            .top(px(GAP))
            .w(px(metrics.left))
            .h(px(metrics.window.1 - GAP * 2.0))
            .flex()
            .flex_col()
            .p(px(6.0))
            .rounded(tokens.panel_radius)
            .bg(tokens.sidebar)
            .shadow_md()
            .child(
                div()
                    .h(px(34.0))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.0))
                    .child(self.tool(
                        "collapse-left",
                        "panel-left",
                        "Collapse sidebar",
                        Command::LeftSidebar,
                        false,
                        cx,
                    ))
                    .child(self.tool("settings", "settings", "Settings", Command::OpenSettings, false, cx))
                    .when(can_add, |bar| {
                        bar.child(self.tool("add-button", "plus", "Add files", Command::AddFiles, false, cx))
                    })
                    .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag)),
            )
            .child(
                div()
                    .id("sidebar-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .overflow_y_scroll()
                    .child(inbox_row)
                    .child(all_row)
                    .child(recent_row)
                    .child(folders_heading)
                    .children(folders)
                    .child(tags_heading)
                    .children(tags),
            )
            .child(div().flex_none().pt(px(4.0)).child(trash_row))
            .test_support()
            .into_any_element()
    }
}

/// What differs between the Folders and Tags headings.
struct Section {
    id: &'static str,
    label: &'static str,
    page: Page,
    closed: bool,
    group: &'static str,
    fold_id: &'static str,
    add_id: &'static str,
    add_label: &'static str,
}

impl Stats {
    pub fn tag_count(&self, tag: TagId) -> usize {
        self.tags.get(&tag).copied().unwrap_or(0)
    }

    pub fn folder_count(&self, folder: FolderId) -> usize {
        self.folders.get(&folder).copied().unwrap_or(0)
    }
}
