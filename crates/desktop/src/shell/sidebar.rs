//! The left sidebar: Inbox, All, Folders, Tags, and Trash. Folders and tags take dropped items.

use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

use gpui_kit::{
    AnyElement, ClickEvent, Context, DragMoveEvent, ExternalPaths, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, WindowControlArea,
    base::TestSupportExt, div, prelude::FluentBuilder, px,
};
use hyve_core::{Destination, FolderId, TagId, View, library::Counts, shortcuts::Command};
use hyve_ui::{Tokens, icon, motion, widgets};

use crate::{
    Hyve,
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

    pub(crate) fn render_sidebar(&mut self, metrics: &Metrics, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let counts = self.sidebar.stats.counts.as_ref();
        let (inbox, all, trash) = counts.map_or((0, 0, 0), |counts| (counts.inbox, counts.all, counts.trash));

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
        let tags: Vec<(TagId, String)> = self.app.library().tags.iter().map(|tag| (tag.id, tag.name.clone())).collect();
        let tags: Vec<AnyElement> = tags
            .into_iter()
            .map(|(tag, name)| {
                let count = self.sidebar.stats.tags.get(&tag).copied().unwrap_or(0);
                let row = self
                    .nav_row(("tag", tag.0 as u64), "tag", name.into(), Some(count), View::Tag(tag), cx)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let entries = vec![
                                Entry::new("Rename…", Choice::RenameTag(tag)).icon("pencil"),
                                Entry::new("Delete tag", Choice::DeleteTag(tag)).icon("trash"),
                            ];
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
        let all_row = self.nav_row("nav-all", "images", "All".into(), Some(all), View::All, cx).test_support();
        let trash_row = self.nav_row("nav-trash", "trash", "Trash".into(), Some(trash), View::Trash, cx);
        let trash_row = self.drop_row(trash_row, Target::Trash, None, cx).test_support();

        let heading = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .h(px(24.0))
                .mt(px(10.0))
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .px(px(8.0))
                .text_size(px(hyve_ui::size::TEXT_SMALL))
                .text_color(tokens.muted)
                .aria_label(label)
        };
        let folders_heading = heading("nav-folders", "Folders")
            .cursor_pointer()
            .when(self.browse.page == Page::Folders, |heading| {
                heading.bg(tokens.selected).rounded(tokens.control_radius)
            })
            .child("Folders")
            .child(
                widgets::icon_button("new-folder", "plus", "New folder", false, cx)
                    .size(px(20.0))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.run(Command::NewFolder, window, cx);
                    }))
                    .test_support(),
            )
            .on_click(cx.listener(|this, _, window, cx| this.run(Command::GoFolders, window, cx)))
            .test_support();

        div()
            .id("sidebar")
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.leave_field(window, cx)))
            .absolute()
            .left(px(GAP))
            .top(px(GAP))
            .w(px(metrics.left))
            .h(px(metrics.window.1 - GAP * 2.0))
            .flex()
            .flex_col()
            .p(px(6.0))
            .rounded(tokens.panel_radius)
            .bg(tokens.sidebar)
            .border_1()
            .border_color(tokens.border)
            .child(
                div()
                    .h(px(34.0))
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(div().flex_1().h_full().window_control_area(WindowControlArea::Drag))
                    .child(
                        widgets::icon_button("settings", "settings", "Settings", false, cx)
                            .on_click(cx.listener(|this, _, window, cx| this.run(Command::OpenSettings, window, cx)))
                            .test_support(),
                    ),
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
                    .child(folders_heading)
                    .children(folders)
                    .when(!tags.is_empty(), |list| list.child(heading("nav-tags", "Tags").child("Tags")))
                    .children(tags),
            )
            .child(div().flex_none().pt(px(4.0)).child(trash_row))
            .test_support()
            .into_any_element()
    }
}

impl Stats {
    pub fn folder_count(&self, folder: FolderId) -> usize {
        self.folders.get(&folder).copied().unwrap_or(0)
    }
}
