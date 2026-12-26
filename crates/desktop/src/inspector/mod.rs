//! The right sidebar: preview, palette, and editable details of what is selected.

use gpui_kit::{
    AnyElement, AppContext, ClickEvent, ClipboardItem, Context, Entity, Focusable, InteractiveElement, IntoElement,
    MouseButton, ObjectFit, ParentElement, SharedString, StatefulInteractiveElement, Styled, StyledImage, Subscription,
    Window, WindowControlArea,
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
    Link,
}

pub(crate) struct Inspector {
    pub name: Entity<InputState>,
    pub link: Entity<InputState>,
    pub tag: Entity<InputState>,
    pub note: Entity<TextareaState>,
    /// The item whose values the fields hold.
    shown: Option<ItemId>,
    stale: bool,
    /// The one value shown as an input; the rest are plain text.
    editing: Option<Editable>,
    hovered_swatch: Option<usize>,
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
            editing: None,
            hovered_swatch: None,
        }
    }

    pub fn subscribe(&self, window: &mut Window, cx: &mut Context<Hyve>) -> Vec<Subscription> {
        let commit = |this: &mut Hyve, event: &InputEvent, window: &mut Window, cx: &mut Context<Hyve>| match event {
            InputEvent::Blur => this.finish_editing(cx),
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
                    this.finish_editing(cx);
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
                InputEvent::Blur => this.finish_editing(cx),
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
            self.finish_editing(cx);
            window.focus(&self.focus, cx);
        }
    }

    fn finish_editing(&mut self, cx: &mut Context<Self>) {
        self.commit_fields(cx);
        self.inspector.editing = None;
        cx.notify();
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
            self.inspector.editing = None;
            self.inspector.hovered_swatch = None;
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
        self.commit_fields(cx);
        self.inspector.editing = Some(field);
        match field {
            Editable::Name => self.inspector.name.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            }),
            Editable::Tag => self.inspector.tag.update(cx, |input, cx| input.focus(window, cx)),
            Editable::Note => self.inspector.note.update(cx, |input, cx| input.focus(window, cx)),
            Editable::Link => self.inspector.link.update(cx, |input, cx| input.focus(window, cx)),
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

    fn info_row(label: &'static str, value: String, tokens: &Tokens) -> gpui_kit::Div {
        div()
            .flex()
            .flex_none()
            .justify_between()
            .gap(px(8.0))
            .text_size(px(hyve_ui::size::TEXT_SMALL))
            .child(div().flex_none().text_color(tokens.muted).child(label))
            .child(div().min_w_0().truncate().child(value))
    }

    /// The card that groups tags, folders, note, and link as divided rows.
    fn card(rows: Vec<gpui_kit::Div>, tokens: &Tokens) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .rounded(tokens.panel_radius)
            .bg(tokens.surface)
            .border_1()
            .border_color(tokens.border)
            .children(rows.into_iter().enumerate().map(|(index, row)| {
                row.flex()
                    .flex_col()
                    .gap(px(6.0))
                    .p(px(10.0))
                    .when(index > 0, |row| row.border_t_1().border_color(tokens.border))
            }))
            .into_any_element()
    }

    fn row_title(title: &'static str, tokens: &Tokens) -> gpui_kit::Div {
        div()
            .flex()
            .flex_col()
            .child(div().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(title))
    }

    /// Plain text that turns into an input when clicked.
    fn text_value(
        &self,
        id: &'static str,
        field: Editable,
        value: &str,
        placeholder: &'static str,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let tokens = Tokens::get(cx);
        let text = if value.is_empty() { placeholder.to_string() } else { value.to_string() };
        div()
            .id(id)
            .min_w_0()
            .rounded(tokens.control_radius)
            .hover(|style| style.bg(tokens.hover))
            .when(value.is_empty(), |line| line.text_color(tokens.muted))
            // Not the value itself: the tile carries the same name.
            .aria_label(match field {
                Editable::Name => "Edit name",
                Editable::Tag => "Add tag",
                Editable::Note => "Edit note",
                Editable::Link => "Edit link",
            })
            .child(text)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.edit_field(field, window, cx);
            }))
    }

    fn rating_row(&self, ids: &[ItemId], cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let mut ratings = ids.iter().filter_map(|id| self.app.item(*id)).map(|item| item.rating);
        let first = ratings.next().unwrap_or(0);
        let rating = if ratings.all(|other| other == first) { first } else { 0 };
        let stars = (1..=5u8).map(|star| {
            // Picking the current rating again removes it.
            let wanted = if star == rating { 0 } else { star };
            div()
                .id(("star", star as usize))
                .size(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(tokens.control_radius)
                .hover(|style| style.bg(tokens.hover))
                .text_size(px(18.0))
                .text_color(if star <= rating { tokens.accent } else { tokens.muted })
                .aria_label(format!("{star} of 5 stars"))
                .child(if star <= rating { "★" } else { "☆" })
                .on_click(cx.listener(move |this, _, _, cx| {
                    let ids = this.selected();
                    let result = this.app.set_rating(&ids, wanted);
                    this.apply(result, cx);
                }))
                .test_support()
        });
        div().flex().flex_none().children(stars).into_any_element()
    }

    /// Tags and folders of one or many items as rows of the card, each removable.
    fn membership(&self, ids: &[ItemId], cx: &mut Context<Self>) -> Vec<gpui_kit::Div> {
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
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                let entries = this.folder_entries(ids.clone());
                this.open_menu(event.position(), entries, cx);
            }))
            .test_support();
        let typing_tag = self.inspector.editing == Some(Editable::Tag);
        let add_tag = widgets::chip("field-tag", "Add tag", cx)
            .child(icon("plus", 11.0).text_color(tokens.muted))
            .on_click(cx.listener(|this, _, window, cx| {
                this.edit_field(Editable::Tag, window, cx);
            }))
            .test_support();

        vec![
            Self::row_title("Tags", &tokens)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(4.0))
                        .children(tag_chips)
                        .when(!typing_tag, |row| row.child(add_tag)),
                )
                .when(typing_tag, |row| row.child(Input::new(&self.inspector.tag)))
                .when(typing_tag && !suggestion_chips.is_empty(), |row| {
                    row.child(div().flex().flex_wrap().gap(px(4.0)).children(suggestion_chips))
                }),
            Self::row_title("Folders", &tokens)
                .child(div().flex().flex_wrap().gap(px(4.0)).children(folder_chips).child(add_folder)),
        ]
    }

    fn choose_folder_page(&mut self, folder: FolderId, cx: &mut Context<Self>) {
        self.go(crate::search::browse::Page::Items(View::Folder(folder)), cx);
    }

    /// Overlapping color circles, with the hovered color's code and share of the picture at the right.
    fn palette(&self, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        const DOT: f32 = 28.0;
        const STEP: f32 = DOT / 2.0;
        let tokens = Tokens::get(cx);
        let count = item.colors.len();
        let shown = item.colors.get(self.inspector.hovered_swatch.unwrap_or(0).min(count.saturating_sub(1)));
        let label = shown.map(|color| {
            let percent = (color.share * 100.0).round();
            let percent = if percent < 1.0 { "<1%".to_string() } else { format!("{percent}%") };
            format!("{}  {percent}", color.rgb.to_hex())
        });
        // Drawn last to first, so the largest color lies on top.
        let dots = item.colors.iter().enumerate().rev().map(|(index, color)| {
            let color = color.rgb;
            let hex: SharedString = color.to_hex().into();
            let copied = hex.clone();
            div()
                .id(("swatch", index))
                .absolute()
                .left(px(STEP * index as f32))
                .top_0()
                .size(px(DOT))
                .rounded_full()
                .border_2()
                .border_color(tokens.sidebar)
                .bg(rgb(color.to_u32()))
                .aria_label(hex)
                // Without this a click on the overlap also reaches the circle below.
                .occlude()
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.inspector.hovered_swatch = Some(index);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.filter_color(color, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string()));
                        this.say(format!("Copied {copied}"), false, cx);
                    }),
                )
                .test_support()
        });
        let dots: Vec<_> = dots.collect();
        let width = if count == 0 { 0.0 } else { STEP * (count - 1) as f32 + DOT };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .child(div().relative().w(px(width)).h(px(DOT)).flex_none().children(dots))
            .when_some(label, |row, label| {
                row.child(
                    div()
                        .id("swatch-label")
                        .text_size(px(hyve_ui::size::TEXT_SMALL))
                        .text_color(tokens.muted)
                        .aria_label(label.clone())
                        .child(label)
                        .test_support(),
                )
            })
            .into_any_element()
    }

    fn single(&mut self, id: ItemId, width: f32, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = Tokens::get(cx);
        let image = self.thumbnail(id, cx);
        let Some(item) = self.app.item(id).cloned() else { return Vec::new() };
        let (shown_width, shown_height) = item.displayed_size();
        let height = (width * shown_height as f32 / shown_width.max(1) as f32).clamp(80.0, 240.0);
        let editing = self.inspector.editing;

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

        let name = if editing == Some(Editable::Name) {
            div().flex_none().child(Input::new(&self.inspector.name)).into_any_element()
        } else {
            self.text_value("field-name", Editable::Name, &item.name, "Untitled", cx)
                .flex_none()
                .text_size(px(16.0))
                .line_height(px(22.0))
                .test_support()
                .into_any_element()
        };
        let mut meta = vec![
            item.kind.label().to_string(),
            format!("{shown_width} × {shown_height}"),
            format::size(item.file_size),
        ];
        meta.extend(item.duration_millis.map(format::duration));

        let mut rows = self.membership(&[id], cx);
        rows.push(Self::row_title("Note", &tokens).child(if editing == Some(Editable::Note) {
            Textarea::new(&self.inspector.note).into_any_element()
        } else {
            self.text_value("field-note", Editable::Note, &item.note, "Add a note", cx)
                .test_support()
                .into_any_element()
        }));
        let link = if editing == Some(Editable::Link) {
            Input::new(&self.inspector.link).into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(
                    self.text_value("field-link", Editable::Link, &item.link, "Add a link", cx)
                        .flex_1()
                        .truncate()
                        .test_support(),
                )
                .when(!item.link.is_empty(), |row| {
                    row.child(
                        widgets::icon_button("open-link", "external-link", "Open link", false, cx)
                            .size(px(24.0))
                            .on_click(cx.listener(move |this, _, _, cx| this.open_link(id, cx)))
                            .test_support(),
                    )
                })
                .into_any_element()
        };
        rows.push(Self::row_title("Link", &tokens).child(link));

        let mut dates = div().flex().flex_col().flex_none().gap(px(4.0));
        if let Some(taken) = item.date_taken {
            dates = dates.child(Self::info_row("Date taken", format::date(taken), &tokens));
        }
        dates = dates.child(Self::info_row("Added", format::date(item.added_at), &tokens)).child(Self::info_row(
            "Modified",
            format::date(item.modified_at),
            &tokens,
        ));
        if let Some(post) = &item.source_post {
            dates = dates.child(Self::info_row("Post by", post.account.clone(), &tokens));
        }

        vec![
            preview.into_any_element(),
            self.palette(&item, cx),
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(6.0))
                .child(name)
                .child(div().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(meta.join(" · ")))
                .into_any_element(),
            self.rating_row(&[id], cx),
            Self::card(rows, &tokens),
            dates.into_any_element(),
        ]
    }

    fn many(&mut self, ids: &[ItemId], cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = Tokens::get(cx);
        let total: u64 = ids.iter().filter_map(|id| self.app.item(*id)).map(|item| item.file_size).sum();
        let rows = self.membership(ids, cx);
        vec![
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(6.0))
                .child(div().text_size(px(16.0)).child(format!("{} items", ids.len())))
                .child(Self::info_row("Total size", format::size(total), &tokens))
                .into_any_element(),
            self.rating_row(ids, cx),
            Self::card(rows, &tokens),
        ]
    }

    /// The newest pictures of the page, fanned out.
    fn library_fan(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let view = self.browse.view().unwrap_or(View::All);
        let covers = self.app.library().covers(view, 3);
        // Left, right, then the newest in the middle and on top.
        let spots = [(-64.0, 22.0, 86, 108, -7i8), (64.0, 22.0, 86, 108, 7), (0.0, 0.0, 108, 136, 0)];
        let order = [2, 0, 1];
        let mut pictures = Vec::new();
        for (spot, place) in spots.iter().enumerate() {
            let Some(id) = order.iter().position(|at| *at == spot).and_then(|index| covers.get(index)).copied() else {
                continue;
            };
            let (shift, top, card_width, card_height, tilt) = *place;
            let Some(image) = self.cover(id, tilt, (card_width, card_height), cx) else { continue };
            let pad = crate::folders::PAD;
            pictures.push(
                div().absolute().left(px((width - card_width as f32) / 2.0 + shift - pad)).top(px(top)).child(
                    gpui_kit::img(image).w(px(card_width as f32 + pad * 2.0)).h(px(card_height as f32 + pad * 2.0)),
                ),
            );
        }
        div().relative().flex_none().w_full().h(px(156.0)).children(pictures).into_any_element()
    }

    /// Shown with nothing selected: the page's pictures and what the library holds.
    fn summary(&mut self, width: f32, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens = Tokens::get(cx);
        self.covers.0.next_frame();
        let fan = self.library_fan(width, cx);
        self.covers.0.evict(window, cx);
        let items: Vec<&Item> = self.order.iter().filter_map(|id| self.app.item(*id)).collect();
        let total: u64 = items.iter().map(|item| item.file_size).sum();
        let videos = items.iter().filter(|item| item.kind.is_video()).count();
        let count = items.len();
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
        let library = self.app.library();
        let mut rows = div().flex().flex_col().flex_none().gap(px(8.0));
        if self.browse.view().is_some() {
            rows = rows
                .child(Self::info_row("Items", count.to_string(), &tokens))
                .child(Self::info_row("Videos", videos.to_string(), &tokens))
                .child(Self::info_row("Disk usage", format::size(total), &tokens));
        }
        rows = rows.child(Self::info_row("Folders", library.folders.len().to_string(), &tokens)).child(Self::info_row(
            "Tags",
            library.tags.len().to_string(),
            &tokens,
        ));
        let location = self.app.storage().local_path("").parent().map(std::path::Path::to_path_buf);
        let location = location.map(|folder| {
            let shown = folder.display().to_string();
            div()
                .id("library-location")
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(2.0))
                .rounded(tokens.control_radius)
                .hover(|style| style.bg(tokens.hover))
                .text_size(px(hyve_ui::size::TEXT_SMALL))
                .aria_label("Open library folder")
                .child(div().text_color(tokens.muted).child("Location"))
                .child(div().child(shown))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Err(error) = hyve_platform::shell::open_file(&folder) {
                        this.failed(&error, cx);
                    }
                }))
                .test_support()
        });
        let mut parts = vec![
            fan,
            div().flex().flex_none().justify_center().text_size(px(16.0)).child(title).into_any_element(),
            rows.into_any_element(),
        ];
        parts.extend(location.map(IntoElement::into_any_element));
        parts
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
            [] => self.summary(width, window, cx),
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
