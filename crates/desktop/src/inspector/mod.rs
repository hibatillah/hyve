//! The right sidebar: preview, palette, and editable details of what is selected.

use gpui_kit::{
    AnyElement, AppContext, ClipboardItem, Context, Entity, Focusable, InteractiveElement, IntoElement, MouseButton,
    ObjectFit, ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage, Subscription, Window,
    WindowControlArea,
    base::TestSupportExt,
    component::input::{Input, InputEvent, InputState, Textarea, TextareaState},
    div,
    prelude::FluentBuilder,
    px, rgb,
};
use hyve_core::{FolderId, Item, ItemId, TagId, View};
use hyve_ui::{Tokens, format, icon, widgets};

use crate::{
    Hyve,
    shell::{GAP, Metrics},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Editable {
    Name,
    Tag,
    Note,
}

pub(crate) struct Inspector {
    pub name: Entity<InputState>,
    pub link: Entity<InputState>,
    pub tag: Entity<InputState>,
    pub note: Entity<TextareaState>,
    /// The item whose values the fields hold.
    shown: Option<ItemId>,
    stale: bool,
}

impl Inspector {
    pub fn new(window: &mut Window, cx: &mut Context<Hyve>) -> Self {
        Self {
            name: cx.new(|cx| InputState::new(window, cx)),
            link: cx.new(|cx| InputState::new(window, cx).placeholder("Paste a link")),
            tag: cx.new(|cx| InputState::new(window, cx).placeholder("Add tag")),
            note: cx.new(|cx| TextareaState::new(window, cx).placeholder("Write a note").rows(4)),
            shown: None,
            stale: true,
        }
    }

    pub fn subscribe(&self, window: &mut Window, cx: &mut Context<Hyve>) -> Vec<Subscription> {
        let commit = |this: &mut Hyve, event: &InputEvent, window: &mut Window, cx: &mut Context<Hyve>| match event {
            InputEvent::Blur => this.commit_fields(cx),
            InputEvent::PressEnter { .. } => {
                this.commit_fields(cx);
                window.focus(&this.focus, cx);
            }
            _ => {}
        };
        vec![
            cx.subscribe_in(&self.name, window, move |this, _, event, window, cx| commit(this, event, window, cx)),
            cx.subscribe_in(&self.link, window, move |this, _, event, window, cx| commit(this, event, window, cx)),
            cx.subscribe_in(&self.note, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Blur) {
                    this.commit_fields(cx);
                }
            }),
            cx.subscribe_in(&self.tag, window, |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    let name = input.read(cx).value().to_string();
                    input.update(cx, |input, cx| input.set_value("", window, cx));
                    this.add_tag_to_selection(&name, cx);
                    // Leave the field, so Ctrl+Z undoes the tag rather than typing.
                    window.focus(&this.focus, cx);
                }
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
        ]
    }

    /// Makes the fields reload from the library at the next frame.
    pub fn invalidate(&mut self) {
        self.stale = true;
    }
}

impl Hyve {
    /// Saves what was typed and takes the keyboard back; a click outside a field does not blur it by itself.
    pub(crate) fn leave_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            self.commit_fields(cx);
            window.focus(&self.focus, cx);
        }
    }

    /// Saves typed changes of the item the fields show.
    pub(crate) fn commit_fields(&mut self, cx: &mut Context<Self>) {
        let Some(item) = self.inspector.shown.and_then(|id| self.app.item(id)) else { return };
        let id = item.id;
        let (name, link, note) = (item.name.clone(), item.link.clone(), item.note.clone());
        let new_name = self.inspector.name.read(cx).value().trim().to_string();
        let new_link = self.inspector.link.read(cx).value().trim().to_string();
        let new_note = self.inspector.note.read(cx).value().trim().to_string();
        if !new_name.is_empty() && new_name != name {
            let result = self.app.rename(id, &new_name);
            self.apply(result, cx);
        }
        if new_link != link {
            let result = self.app.set_link(id, &new_link);
            self.apply(result, cx);
        }
        if new_note != note {
            let result = self.app.set_note(id, &new_note);
            self.apply(result, cx);
        }
    }

    fn sync_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match self.selected().as_slice() {
            [id] => Some(*id),
            _ => None,
        };
        if !self.inspector.stale && self.inspector.shown == target {
            return;
        }
        if self.inspector.shown != target {
            self.commit_fields(cx);
        }
        self.inspector.shown = target;
        self.inspector.stale = false;
        let (name, link, note) = target
            .and_then(|id| self.app.item(id))
            .map(|item| (item.name.clone(), item.link.clone(), item.note.clone()))
            .unwrap_or_default();
        // A field being typed in keeps its text.
        for (input, value) in [(&self.inspector.name, name), (&self.inspector.link, link)] {
            if !input.focus_handle(cx).is_focused(window) {
                input.update(cx, |input, cx| input.set_value(value, window, cx));
            }
        }
        if !self.inspector.note.focus_handle(cx).is_focused(window) {
            self.inspector.note.update(cx, |input, cx| input.set_value(note, window, cx));
        }
    }

    /// Puts the cursor in a field, showing the sidebar first. Returns false when there is no room.
    pub(crate) fn edit_field(&mut self, field: Editable, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.app.settings().right_sidebar_visible {
            self.save(cx, |settings| settings.right_sidebar_visible = true);
        }
        if self.metrics(window).right == 0.0 || self.preview.is_some() {
            return false;
        }
        self.sync_fields(window, cx);
        match field {
            Editable::Name => self.inspector.name.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            }),
            Editable::Tag => self.inspector.tag.update(cx, |input, cx| input.focus(window, cx)),
            Editable::Note => self.inspector.note.update(cx, |input, cx| input.focus(window, cx)),
        }
        cx.notify();
        true
    }

    pub(crate) fn add_tag_to_selection(&mut self, name: &str, cx: &mut Context<Self>) {
        let ids = self.selected();
        if name.trim().is_empty() || ids.is_empty() {
            return;
        }
        let result = self.app.add_tag(&ids, name);
        self.apply(result, cx);
    }

    fn section(title: &'static str, tokens: &Tokens) -> gpui_kit::Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(5.0))
            .child(div().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(title))
    }

    fn info_row(label: &'static str, value: String, tokens: &Tokens) -> gpui_kit::Div {
        div()
            .flex()
            .justify_between()
            .gap(px(8.0))
            .text_size(px(hyve_ui::size::TEXT_SMALL))
            .child(div().text_color(tokens.muted).child(label))
            .child(div().min_w_0().truncate().child(value))
    }

    /// Tags and folders of one or many items, each removable, plus ways to add more.
    fn membership(&self, ids: &[ItemId], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = Tokens::get(cx);
        let library = self.app.library();
        let mut tags: Vec<TagId> = Vec::new();
        let mut folders: Vec<FolderId> = Vec::new();
        for item in ids.iter().filter_map(|id| library.item(*id)) {
            tags.extend(item.tag_ids.iter().filter(|tag| !tags.contains(tag)).copied().collect::<Vec<_>>());
            folders
                .extend(item.folder_ids.iter().filter(|folder| !folders.contains(folder)).copied().collect::<Vec<_>>());
        }
        let tag_chips: Vec<(TagId, String)> =
            tags.iter().filter_map(|id| library.tag(*id).map(|tag| (tag.id, tag.name.clone()))).collect();
        let folder_chips: Vec<(FolderId, String)> = folders.iter().map(|id| (*id, library.folder_path(*id))).collect();

        // Existing tags that match what is being typed.
        let typed = self.inspector.tag.read(cx).value().trim().to_lowercase();
        let suggestions: Vec<String> = library
            .tags
            .iter()
            .filter(|tag| !typed.is_empty() && !tags.contains(&tag.id) && tag.name.to_lowercase().contains(&typed))
            .take(5)
            .map(|tag| tag.name.clone())
            .collect();

        let tag_chips = tag_chips.into_iter().map(|(tag, name)| {
            widgets::chip(("item-tag", tag.0 as u64), name, cx)
                .child(
                    div()
                        .id(("remove-tag", tag.0 as u64))
                        .aria_label("Remove tag")
                        .child(icon("x", 11.0).text_color(tokens.muted))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let ids = this.selected();
                            let result = this.app.remove_tag(&ids, tag);
                            this.apply(result, cx);
                        }))
                        .test_support(),
                )
                .test_support()
        });
        let tag_chips: Vec<_> = tag_chips.collect();
        let suggestion_chips = suggestions.into_iter().enumerate().map(|(index, name)| {
            widgets::chip(("suggest-tag", index), name.clone(), cx)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.inspector.tag.update(cx, |input, cx| input.set_value("", window, cx));
                    this.add_tag_to_selection(&name, cx);
                }))
                .test_support()
        });
        let suggestion_chips: Vec<_> = suggestion_chips.collect();
        let folder_chips = folder_chips.into_iter().map(|(folder, path)| {
            widgets::chip(("item-folder", folder.0 as u64), path, cx)
                .child(
                    div()
                        .id(("remove-folder", folder.0 as u64))
                        .aria_label("Remove from folder")
                        .child(icon("x", 11.0).text_color(tokens.muted))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            let ids = this.selected();
                            let result = this.app.remove_from_folder(&ids, folder);
                            this.apply(result, cx);
                        }))
                        .test_support(),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.choose_folder_page(folder, cx)))
                .test_support()
        });
        let folder_chips: Vec<_> = folder_chips.collect();
        let ids = ids.to_vec();
        let add_folder = widgets::chip("add-folder", "Add to folder", cx)
            .child(icon("plus", 11.0).text_color(tokens.muted))
            .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, _, cx| {
                let entries = this.folder_entries(ids.clone());
                this.open_menu(event.position(), entries, cx);
            }))
            .test_support();

        vec![
            Self::section("Tags", &tokens)
                .child(div().flex().flex_wrap().gap(px(4.0)).children(tag_chips))
                .child(Input::new(&self.inspector.tag))
                .when(!suggestion_chips.is_empty(), |section| {
                    section.child(div().flex().flex_wrap().gap(px(4.0)).children(suggestion_chips))
                })
                .into_any_element(),
            Self::section("Folders", &tokens)
                .child(div().flex().flex_wrap().gap(px(4.0)).children(folder_chips).child(add_folder))
                .into_any_element(),
        ]
    }

    fn choose_folder_page(&mut self, folder: FolderId, cx: &mut Context<Self>) {
        self.go(crate::search::browse::Page::Items(View::Folder(folder)), cx);
    }

    fn single(&mut self, id: ItemId, width: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = Tokens::get(cx);
        let image = self.thumbnail(id, cx);
        let Some(item) = self.app.item(id).cloned() else { return Vec::new() };
        let (shown_width, shown_height) = item.displayed_size();
        let height = (width * shown_height as f32 / shown_width.max(1) as f32).clamp(80.0, 240.0);

        let preview = div()
            .id("inspector-preview")
            .flex_none()
            .w_full()
            .h(px(height))
            .relative()
            .rounded(tokens.tile_radius)
            .aria_label("Preview")
            .when_some(image, |preview, image| {
                preview.child(
                    widgets::picture(image, px(width), px(height))
                        .id("inspector-picture")
                        .object_fit(ObjectFit::Contain)
                        .rounded(tokens.tile_radius)
                        .test_support(),
                )
            })
            .when(item.kind.is_video(), |preview| {
                preview.child(
                    div().absolute().inset_0().flex().items_center().justify_center().child(
                        div()
                            .size(px(40.0))
                            .rounded_full()
                            .bg(gpui_kit::rgba(0x000000a6))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon("play", 18.0).text_color(rgb(0xffffff))),
                    ),
                )
            })
            .on_click(cx.listener(move |this, _, window, cx| this.open_preview(id, window, cx)))
            .test_support();

        let palette =
            div().flex().flex_none().gap(px(4.0)).children(item.colors.iter().enumerate().map(|(index, color)| {
                let color = color.rgb;
                let hex: SharedString = color.to_hex().into();
                let tooltip = SharedString::from(format!("{hex}: click to filter, right-click to copy"));
                div()
                    .id(("swatch", index))
                    .flex_1()
                    .h(px(22.0))
                    .rounded(tokens.control_radius)
                    .border_1()
                    .border_color(tokens.border)
                    .bg(rgb(color.to_u32()))
                    .aria_label(hex.clone())
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tooltip.clone()).build(window, cx)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.filter_color(color, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(hex.to_string()));
                            this.say(format!("Copied {hex}"), false, cx);
                        }),
                    )
                    .test_support()
            }));

        let link_row = div()
            .flex()
            .gap(px(4.0))
            .items_center()
            .child(div().flex_1().child(Input::new(&self.inspector.link)))
            .when(!item.link.is_empty(), |row| {
                row.child(
                    widgets::icon_button("open-link", "external-link", "Open link", false, cx)
                        .on_click(cx.listener(move |this, _, _, cx| this.open_link(id, cx)))
                        .test_support(),
                )
            });

        let mut info = Self::section("Info", &tokens)
            .child(Self::info_row("Type", item.kind.label().into(), &tokens))
            .child(Self::info_row("Dimensions", format!("{shown_width} × {shown_height}"), &tokens))
            .child(Self::info_row("File size", format::size(item.file_size), &tokens));
        if let Some(duration) = item.duration_millis {
            info = info.child(Self::info_row("Duration", format::duration(duration), &tokens));
        }
        if let Some(taken) = item.date_taken {
            info = info.child(Self::info_row("Date taken", format::date(taken), &tokens));
        }
        info = info.child(Self::info_row("Added", format::date(item.added_at), &tokens)).child(Self::info_row(
            "Modified",
            format::date(item.modified_at),
            &tokens,
        ));
        if let Some(post) = &item.source_post {
            info = info.child(Self::info_row("Post by", post.account.clone(), &tokens));
        }

        let mut parts = vec![
            preview.into_any_element(),
            palette.into_any_element(),
            Self::section("Name", &tokens).child(Input::new(&self.inspector.name)).into_any_element(),
        ];
        parts.extend(self.membership(&[id], cx));
        parts.push(Self::section("Note", &tokens).child(Textarea::new(&self.inspector.note)).into_any_element());
        parts.push(Self::section("Link", &tokens).child(link_row).into_any_element());
        parts.push(info.into_any_element());
        parts
    }

    fn many(&mut self, ids: &[ItemId], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = Tokens::get(cx);
        let total: u64 = ids.iter().filter_map(|id| self.app.item(*id)).map(|item| item.file_size).sum();
        let mut parts = vec![
            Self::section("Selection", &tokens)
                .child(div().text_size(px(15.0)).child(format!("{} items", ids.len())))
                .child(Self::info_row("Total size", format::size(total), &tokens))
                .into_any_element(),
        ];
        parts.extend(self.membership(ids, cx));
        parts
    }

    fn summary(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = Tokens::get(cx);
        let items: Vec<&Item> = self.order.iter().filter_map(|id| self.app.item(*id)).collect();
        let total: u64 = items.iter().map(|item| item.file_size).sum();
        let videos = items.iter().filter(|item| item.kind.is_video()).count();
        let title = match self.browse.view() {
            Some(View::Folder(id)) => self.app.library().folder_path(id),
            Some(View::Tag(id)) => self.app.library().tag(id).map(|tag| format!("#{}", tag.name)).unwrap_or_default(),
            Some(View::Inbox) => "Inbox".into(),
            Some(View::Trash) => "Trash".into(),
            Some(View::All) => "All".into(),
            Some(View::RecentlyUsed) => "Recently used".into(),
            None if self.browse.page == crate::search::browse::Page::Tags => "Tags".into(),
            None => "Folders".into(),
        };
        let mut section = Self::section("Summary", &tokens).child(div().text_size(px(15.0)).child(title));
        if self.browse.view().is_some() {
            section = section
                .child(Self::info_row("Items", items.len().to_string(), &tokens))
                .child(Self::info_row("Videos", videos.to_string(), &tokens))
                .child(Self::info_row("Total size", format::size(total), &tokens));
        } else {
            let library = self.app.library();
            let (label, count) = if self.browse.page == crate::search::browse::Page::Tags {
                ("Tags", library.tags.len())
            } else {
                ("Folders", library.folders.len())
            };
            section = section.child(Self::info_row(label, count.to_string(), &tokens));
        }
        vec![section.into_any_element()]
    }

    pub(crate) fn render_inspector(
        &mut self,
        metrics: &Metrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.sync_fields(window, cx);
        let tokens = Tokens::get(cx);
        let ids = self.selected();
        let width = metrics.right - 26.0;
        let parts = match ids.as_slice() {
            [] => self.summary(cx),
            [id] => self.single(*id, width, cx),
            _ => self.many(&ids, cx),
        };
        div()
            .id("inspector")
            .absolute()
            .top(px(GAP))
            .right(px(GAP - metrics.right_offset))
            .w(px(metrics.right))
            .h(px(metrics.window.1 - GAP * 2.0))
            .flex()
            .flex_col()
            .rounded(tokens.panel_radius)
            .bg(tokens.sidebar)
            .shadow_md()
            // The window buttons sit on this row.
            .child(div().h(px(38.0)).flex_none().window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .id("inspector-body")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .px(px(12.0))
                    .pb(px(12.0))
                    .overflow_y_scroll()
                    .children(parts),
            )
            .test_support()
            .into_any_element()
    }
}
