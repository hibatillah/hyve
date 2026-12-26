//! One popup menu for right clicks, dropdowns, and filter choices. In its own blurred window when
//! translucency is on (see `glass`), otherwise inside the main window.

use std::time::Instant;

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, SharedString,
    StatefulInteractiveElement, Styled, Window, anchored, base::TestSupportExt, deferred, div, prelude::FluentBuilder,
    px, rgb,
};
use hyve_core::{
    FolderId, ItemId, MediaKind, TagId, View,
    filter::{Presence, Shape},
    shortcuts::{Command, display},
};
use hyve_ui::{Tokens, icon, motion, widgets};

use crate::{
    Hyve,
    search::filters::{Category, RangeChoice},
};

const WIDTH: f32 = 264.0;

/// What a menu row does.
#[derive(Clone, Debug)]
pub(crate) enum Choice {
    Command(Command),
    RemoveFromFolder(FolderId),
    AddToFolder(FolderId),
    NewFolderFor(Vec<ItemId>),
    FolderPicker(Vec<ItemId>),
    AddTag(TagId),
    TagPicker(Vec<ItemId>),
    OpenFolder(FolderId),
    RenameFolder(FolderId),
    NewSubfolder(FolderId),
    DeleteFolder(FolderId),
    RenameTag(TagId),
    DeleteTag(TagId),
    Rate(u8),
    FilterRating(u8),
    FilterCategory(Category),
    EmptyTrash,
    FilterTag(TagId),
    FilterFolder(FolderId),
    FilterFormat(MediaKind),
    FilterShape(Shape),
    FilterColor(u32),
    FilterRange(RangeChoice),
    FilterNote(Option<Presence>),
    FilterLink(Option<Presence>),
}

#[derive(Clone, Default)]
pub(crate) struct Entry {
    label: SharedString,
    icon: Option<&'static str>,
    key: Option<SharedString>,
    checked: bool,
    /// Stays open after a choice, for lists where several can be picked.
    keep_open: bool,
    swatch: Option<u32>,
    indent: bool,
    choice: Option<Choice>,
    /// A row of square buttons instead of one row of text.
    tiles: Vec<Entry>,
    /// A row of five stars showing this rating.
    stars: Option<u8>,
}

impl Entry {
    pub fn new(label: impl Into<SharedString>, choice: Choice) -> Self {
        Self { label: label.into(), choice: Some(choice), ..Default::default() }
    }

    pub fn tiles(tiles: Vec<Entry>) -> Self {
        Self { tiles, ..Default::default() }
    }

    pub fn stars(rating: u8) -> Self {
        Self { stars: Some(rating), ..Default::default() }
    }

    pub fn separator() -> Self {
        Self::default()
    }

    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = Some(name);
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }

    pub fn swatch(mut self, color: u32) -> Self {
        self.swatch = Some(color);
        self
    }

    pub fn indent(mut self, indent: bool) -> Self {
        self.indent = indent;
        self
    }
}

type Source = Box<dyn Fn(&Hyve) -> Vec<Entry>>;

pub(crate) struct Menu {
    pub position: Point<Pixels>,
    pub entries: Vec<Entry>,
    /// Rebuilds the entries after a choice that keeps the menu open.
    pub source: Option<Source>,
    pub opened: Instant,
}

impl Hyve {
    pub(crate) fn open_menu(&mut self, position: Point<Pixels>, entries: Vec<Entry>, cx: &mut Context<Self>) {
        self.menu = Some(Menu { position, entries, source: None, opened: Instant::now() });
        cx.notify();
    }

    /// A menu whose ticks update while it stays open.
    pub(crate) fn open_checklist(
        &mut self,
        position: Point<Pixels>,
        source: impl Fn(&Hyve) -> Vec<Entry> + 'static,
        cx: &mut Context<Self>,
    ) {
        let entries = source(self);
        self.menu = Some(Menu { position, entries, source: Some(Box::new(source)), opened: Instant::now() });
        cx.notify();
    }

    pub(crate) fn close_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = self.menu.take().is_some();
        if closed {
            cx.notify();
        }
        closed
    }

    /// The entry for a command, showing the key that runs it.
    pub(crate) fn command_entry(&self, command: Command, label: &str) -> Entry {
        let mut entry = Entry::new(label.to_string(), Choice::Command(command));
        entry.key = command.key(&self.app.settings().shortcuts).map(|key| display(key).into());
        entry
    }

    pub(crate) fn render_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.glass_on(cx) {
            return None;
        }
        let position = self.menu.as_ref()?.position;
        let panel = self.menu_panel(false, window, cx)?;
        Some(
            deferred(anchored().position(position).snap_to_window_with_margin(px(8.0)).child(panel))
                .with_priority(2)
                .into_any_element(),
        )
    }

    /// The menu's rows, for either window. In its own window the window draws the frame.
    pub(crate) fn menu_panel(
        &mut self,
        glass: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let tokens = Tokens::get(cx);
        let tokens = if glass { tokens.on_glass() } else { tokens };
        let shown = menu.opened.elapsed().as_secs_f32() / motion::MENU.as_secs_f32();
        let shown = if self.gallery.animate && !glass { motion::ease_out(shown) } else { 1.0 };
        if shown < 1.0 {
            window.request_animation_frame();
        }
        let height = f32::from(window.viewport_size().height);
        let rows = menu.entries.iter().enumerate().map(|(index, entry)| {
            if !entry.tiles.is_empty() {
                let tiles = entry.tiles.iter().enumerate().filter_map(|(number, tile)| {
                    let choice = tile.choice.clone()?;
                    Some(
                        div()
                            .id(("menu-tile", number))
                            .flex_1()
                            .h(px(56.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(4.0))
                            .rounded(tokens.control_radius)
                            .bg(tokens.hover)
                            .hover(|style| style.bg(tokens.selected))
                            .text_size(px(hyve_ui::size::TEXT_SMALL))
                            .aria_label(tile.label.clone())
                            .when_some(tile.icon, |button, name| button.child(icon(name, 16.0)))
                            .child(tile.label.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                let choice = choice.clone();
                                this.in_main(window, cx, move |this, window, cx| {
                                    this.choose(choice, false, window, cx)
                                });
                            }))
                            .test_support(),
                    )
                });
                return div().flex().flex_none().gap(px(4.0)).pb(px(2.0)).children(tiles).into_any_element();
            }
            if let Some(rating) = entry.stars {
                let stars = (1..=5u8).map(|star| {
                    // Picking the current rating again removes it.
                    let wanted = if star == rating { 0 } else { star };
                    div()
                        .id(("menu-star", star as usize))
                        .size(px(hyve_ui::size::CONTROL))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(tokens.control_radius)
                        .hover(|style| style.bg(tokens.hover))
                        .text_color(if star <= rating { tokens.accent } else { tokens.muted })
                        .text_size(px(18.0))
                        .aria_label(format!("Rate {star}"))
                        .child(if star <= rating { "★" } else { "☆" })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.in_main(window, cx, move |this, window, cx| {
                                this.choose(Choice::Rate(wanted), false, window, cx)
                            });
                        }))
                        .test_support()
                });
                return div().flex().flex_none().justify_center().children(stars).into_any_element();
            }
            let Some(choice) = entry.choice.clone() else {
                return div().flex_none().h(px(1.0)).my(px(4.0)).mx(px(8.0)).bg(tokens.border).into_any_element();
            };
            let keep_open = entry.keep_open;
            widgets::row(("menu-entry", index), false, cx)
                .aria_label(entry.label.clone())
                .when(entry.indent, |row| row.pl(px(24.0)))
                .child(
                    div()
                        .w(px(15.0))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .when(entry.checked, |slot| slot.child(icon("check", 14.0).text_color(tokens.accent)))
                        .when_some(entry.icon.filter(|_| !entry.checked), |slot, name| {
                            slot.child(icon(name, 14.0).text_color(tokens.muted))
                        }),
                )
                .when_some(entry.swatch, |row, color| {
                    row.child(
                        div()
                            .size(px(12.0))
                            .flex_none()
                            .rounded_full()
                            .border_1()
                            .border_color(tokens.border)
                            .bg(rgb(color)),
                    )
                })
                .child(div().flex_1().min_w_0().truncate().child(entry.label.clone()))
                .when_some(entry.key.clone(), |row, key| {
                    row.child(
                        div().flex_none().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(key),
                    )
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    let choice = choice.clone();
                    this.in_main(window, cx, move |this, window, cx| this.choose(choice, keep_open, window, cx));
                }))
                .test_support()
                .into_any_element()
        });
        let panel = div()
            .id("menu")
            .occlude()
            .w(px(WIDTH))
            .max_h(px(height - 80.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .p(px(4.0))
            .when(!glass, |panel| {
                panel.rounded(tokens.panel_radius).bg(tokens.popover).border_1().border_color(tokens.border).shadow_lg()
            })
            .text_color(tokens.foreground)
            .opacity(shown)
            .mt(px((1.0 - shown) * -6.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.close_menu(cx);
            }))
            .children(rows)
            .test_support();
        Some(panel.into_any_element())
    }

    fn choose(&mut self, choice: Choice, keep_open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.menu.as_ref().map(|menu| menu.position);
        if !keep_open {
            self.menu = None;
        }
        let ids = self.selected();
        match choice {
            Choice::Command(command) => self.run(command, window, cx),
            Choice::AddToFolder(folder) => {
                let result = self.app.add_to_folder(&ids, folder);
                self.apply(result, cx);
            }
            Choice::RemoveFromFolder(folder) => {
                let result = self.app.remove_from_folder(&ids, folder);
                self.apply(result, cx);
            }
            Choice::NewFolderFor(ids) => self.ask_new_folder(None, ids, window, cx),
            Choice::FolderPicker(ids) => {
                if let Some(position) = position {
                    let entries = self.folder_entries(ids);
                    self.open_menu(position, entries, cx);
                }
            }
            Choice::TagPicker(ids) => {
                if let Some(position) = position {
                    let entries = self.tag_entries(ids);
                    self.open_menu(position, entries, cx);
                }
            }
            Choice::AddTag(tag) => {
                if let Some(name) = self.app.library().tag(tag).map(|tag| tag.name.clone()) {
                    let result = self.app.add_tag(&ids, &name);
                    self.apply(result, cx);
                }
            }
            Choice::OpenFolder(folder) => self.go(crate::search::browse::Page::Items(View::Folder(folder)), cx),
            Choice::RenameFolder(folder) => self.ask_rename_folder(folder, window, cx),
            Choice::NewSubfolder(folder) => self.ask_new_folder(Some(folder), Vec::new(), window, cx),
            Choice::DeleteFolder(folder) => self.ask_delete_folder(folder, window, cx),
            Choice::RenameTag(tag) => self.ask_rename_tag(tag, window, cx),
            Choice::DeleteTag(tag) => self.ask_delete_tag(tag, window, cx),
            Choice::Rate(rating) => {
                let result = self.app.set_rating(&ids, rating);
                self.apply(result, cx);
            }
            Choice::FilterCategory(category) => {
                if let Some(position) = position {
                    self.open_filter(position, category, cx);
                }
            }
            Choice::EmptyTrash => self.ask_empty_trash(window, cx),
            filter => self.choose_filter(filter, cx),
        }
        if keep_open
            && let Some(menu) = &self.menu
            && let Some(source) = &menu.source
        {
            let entries = source(self);
            if let Some(menu) = &mut self.menu {
                menu.entries = entries;
            }
        }
        cx.notify();
    }

    /// Every folder, for "Add to folder".
    pub(crate) fn folder_entries(&self, ids: Vec<ItemId>) -> Vec<Entry> {
        let library = self.app.library();
        let mut entries = Vec::new();
        for folder in library.children(None) {
            for (folder, nested) in
                std::iter::once((folder, false)).chain(library.children(Some(folder.id)).map(|child| (child, true)))
            {
                let member =
                    ids.iter().all(|id| library.item(*id).is_some_and(|item| item.folder_ids.contains(&folder.id)));
                entries.push(
                    Entry::new(folder.name.clone(), Choice::AddToFolder(folder.id))
                        .icon("folder")
                        .checked(member && !ids.is_empty())
                        .indent(nested),
                );
            }
        }
        if !entries.is_empty() {
            entries.push(Entry::separator());
        }
        entries.push(Entry::new("New folder…", Choice::NewFolderFor(ids)).icon("folder-plus"));
        entries
    }

    pub(crate) fn tag_entries(&self, ids: Vec<ItemId>) -> Vec<Entry> {
        let library = self.app.library();
        let mut entries: Vec<Entry> = library
            .tags
            .iter()
            .map(|tag| {
                let member = ids.iter().all(|id| library.item(*id).is_some_and(|item| item.tag_ids.contains(&tag.id)));
                Entry::new(tag.name.clone(), Choice::AddTag(tag.id)).icon("tag").checked(member && !ids.is_empty())
            })
            .collect();
        if !entries.is_empty() {
            entries.push(Entry::separator());
        }
        entries.push(self.command_entry(Command::AddTag, "New tag…").icon("plus"));
        entries
    }

    /// The right-click menu of an item.
    pub(crate) fn item_menu(
        &mut self,
        id: ItemId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        if !self.selection.contains(id) {
            self.selection.only(id);
            self.inspector.invalidate();
        }
        let ids = self.selected();
        let entries = if self.browse.view() == Some(View::Trash) {
            vec![
                self.command_entry(Command::Preview, "Preview").icon("eye"),
                self.command_entry(Command::PutBack, "Put back").icon("undo-2"),
                Entry::separator(),
                self.command_entry(Command::DeleteForever, "Delete forever").icon("trash"),
                Entry::new("Empty Trash", Choice::EmptyTrash),
            ]
        } else {
            let rating = self.app.item(id).map_or(0, |item| item.rating);
            let mut entries = vec![
                Entry::tiles(vec![
                    self.command_entry(Command::Preview, "Preview").icon("eye"),
                    self.command_entry(Command::OpenWithDefaultApp, "Open").icon("external-link"),
                    self.command_entry(Command::ShowInExplorer, "Explorer").icon("folder-open"),
                    self.command_entry(Command::Copy, "Copy").icon("copy"),
                ]),
                Entry::stars(rating),
                Entry::separator(),
                self.command_entry(Command::Rename, "Rename").icon("pencil"),
                Entry::new("Add to folder…", Choice::FolderPicker(ids.clone())).icon("folder-plus"),
            ];
            if let Some(View::Folder(folder)) = self.browse.view() {
                entries.push(Entry::new("Remove from folder", Choice::RemoveFromFolder(folder)).icon("folder-minus"));
            }
            entries.extend([
                Entry::new("Add tag…", Choice::TagPicker(ids)).icon("tag"),
                Entry::separator(),
                self.command_entry(Command::RotateRight, "Rotate right").icon("rotate-cw"),
                self.command_entry(Command::RotateLeft, "Rotate left").icon("rotate-ccw"),
                self.command_entry(Command::FlipHorizontal, "Flip horizontally").icon("flip-horizontal-2"),
                self.command_entry(Command::FlipVertical, "Flip vertically").icon("flip-vertical-2"),
                Entry::separator(),
                self.command_entry(Command::Export, "Export…").icon("download"),
                self.command_entry(Command::MoveToTrash, "Move to Trash").icon("trash"),
            ]);
            entries
        };
        self.open_menu(position, entries, cx);
    }
}

impl Hyve {
    /// Right click on empty gallery space.
    pub(crate) fn background_menu(
        &mut self,
        event: &gpui_kit::MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.gallery.over_item(event.position) {
            return;
        }
        window.focus(&self.focus, cx);
        let mut entries = Vec::new();
        if self.browse.view() == Some(View::Trash) {
            entries.push(Entry::new("Empty Trash", Choice::EmptyTrash).icon("trash"));
        } else {
            entries.push(self.command_entry(Command::AddFiles, "Add files…"));
            entries.push(self.command_entry(Command::Paste, "Paste"));
            entries.push(self.command_entry(Command::NewFolder, "New folder"));
        }
        entries.push(Entry::separator());
        entries.push(self.command_entry(Command::SelectAll, "Select all"));
        self.open_menu(event.position, entries, cx);
    }
}
