//! What each gallery tile draws, in Grid, Masonry, and List.

use crate::{Hyve, gallery::drag::DraggedItems};
use gpui_kit::{
    AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ObjectFit,
    ParentElement, StatefulInteractiveElement, Styled, StyledImage, base::TestSupportExt, div, prelude::FluentBuilder,
    px,
};
use hyve_core::{
    ItemId, View,
    settings::{ImageFit, ViewMode},
};
use hyve_layout::{Frame, Mode};
use hyve_ui::{Tokens, format, widgets};
use std::rc::Rc;

use super::*;

fn badge(text: String, tokens: &Tokens) -> gpui_kit::Div {
    div()
        .absolute()
        .h(px(18.0))
        .px(px(5.0))
        .flex()
        .items_center()
        .rounded(tokens.control_radius.min(px(5.0)))
        .bg(gpui_kit::rgba(0x000000a6))
        .text_color(gpui_kit::rgb(0xffffff))
        .text_size(px(hyve_ui::size::TEXT_SMALL))
        .child(text)
}

impl Hyve {
    pub(super) fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let (title, hint) = if self.browse.is_narrowed() {
            ("Nothing matches", "Change the search or remove a filter.")
        } else {
            match self.browse.view() {
                Some(View::Trash) => ("Trash is empty", "Items stay here for 30 days."),
                Some(View::Inbox) => ("Inbox is empty", "Items without a folder show here."),
                Some(View::RecentlyUsed) => ("Nothing used yet", "Items you open or preview show here."),
                _ => ("Drop files here", "Images and MP4 videos. Or press Ctrl+O, or Ctrl+V to paste."),
            }
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .child(div().text_size(px(16.0)).child(title))
            .child(div().text_color(tokens.muted).child(hint))
            .into_any_element()
    }

    pub(super) fn render_scrollbar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let maximum = self.gallery.maximum_scroll();
        if maximum <= 0.0 {
            return None;
        }
        let height = self.gallery.height;
        let thumb = (height * height / (height + maximum)).max(32.0);
        let top = self.gallery.scroll.clamp(0.0, maximum) / maximum * (height - thumb);
        let tokens = Tokens::get(cx);
        let held = self.gallery.scrollbar_grab.is_some();
        // A strip along the right edge; the thumb shows only while the pointer is on it or dragging it.
        Some(
            div()
                .id("scrollbar-strip")
                .group("scrollbar")
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(14.0))
                .child(
                    div()
                        .id("scrollbar")
                        .absolute()
                        .right(px(3.0))
                        .top(px(top))
                        .w(px(8.0))
                        .h(px(thumb))
                        .rounded_full()
                        .bg(tokens.border_strong)
                        .opacity(if held { 1.0 } else { 0.0 })
                        .group_hover("scrollbar", |style| style.opacity(1.0))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                let grab = f32::from(event.position.y) - this.gallery.origin.1 - top;
                                this.gallery.scrollbar_grab = Some(grab);
                                cx.stop_propagation();
                            }),
                        ),
                )
                .test_support()
                .into_any_element(),
        )
    }

    pub(super) fn tile_frame(&self, frame: Frame) -> gpui_kit::Div {
        div()
            .absolute()
            .left(px(PAD + frame.rect.x))
            .top(px(PAD_TOP + frame.rect.y - self.gallery.scroll))
            .w(px(frame.rect.width))
            .h(px(frame.rect.height))
            .opacity(frame.opacity)
    }

    /// A tile just outside the screen or on its way out: drawn, but not interactive.
    pub(super) fn render_quiet_tile(&mut self, id: ItemId, frame: Frame, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let image = self.thumbnail(id, cx);
        let caption = self.gallery.laid_out.map_or(0.0, |options| options.caption_height);
        let height = (frame.rect.height - caption).max(0.0);
        let mut picture = div().w_full().h(px(height)).rounded(tokens.tile_radius);
        picture = match image {
            Some(image) => picture.child(
                widgets::picture(image, px(frame.rect.width), px(height))
                    .object_fit(self.fit())
                    .rounded(tokens.tile_radius),
            ),
            None => picture.bg(tokens.hover),
        };
        self.tile_frame(frame).child(picture).into_any_element()
    }

    pub(super) fn render_pending_tile(&mut self, frame: Frame, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let caption = self.gallery.laid_out.map_or(0.0, |options| options.caption_height);
        self.tile_frame(frame)
            .child(
                div()
                    .w_full()
                    .h(px((frame.rect.height - caption).max(0.0)))
                    .rounded(tokens.tile_radius)
                    .border_1()
                    .border_color(tokens.border)
                    .bg(tokens.hover)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(tokens.muted)
                    .child("Adding…"),
            )
            .into_any_element()
    }

    pub(super) fn fit(&self) -> ObjectFit {
        let settings = self.app.settings();
        if settings.view_mode == ViewMode::Grid && settings.image_fit == ImageFit::Fit {
            ObjectFit::Contain
        } else {
            ObjectFit::Cover
        }
    }

    pub(super) fn render_tile(
        &mut self,
        id: ItemId,
        frame: Frame,
        selected_ids: &Rc<Vec<ItemId>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::get(cx);
        let thumbnail = self.thumbnail(id, cx);
        let video_frame = self.hover_frame(id);
        let Some(item) = self.app.item(id) else { return div().into_any_element() };
        let list = self.layout_mode() == Mode::List;
        let selected = self.selection.contains(id);
        let settings = self.app.settings();
        let info = settings.item_info;
        let caption = self.gallery.laid_out.map_or(0.0, |options| options.caption_height);
        let picture_height = (frame.rect.height - caption).max(0.0);
        let fit = if video_frame.is_some() { ObjectFit::Cover } else { self.fit() };

        let (width, height) =
            if list { (frame.rect.height - 8.0, frame.rect.height - 8.0) } else { (frame.rect.width, picture_height) };
        let mut picture = div().relative().flex_none().h(px(height)).rounded(tokens.tile_radius).overflow_hidden();
        picture = picture.w(px(width));
        picture = match video_frame.or_else(|| thumbnail.clone()) {
            Some(image) => picture.child(
                widgets::picture(image, px(width), px(height))
                    .id(("picture", id.0 as u64))
                    .object_fit(fit)
                    .rounded(tokens.tile_radius)
                    .test_support(),
            ),
            None => picture.bg(tokens.hover),
        };
        if !list {
            if let Some(duration) = item.duration_millis {
                picture = picture.child(badge(format::duration(duration), &tokens).right(px(6.0)).bottom(px(6.0)));
            }
            if info.format_badge {
                picture = picture.child(badge(item.kind.label().to_string(), &tokens).left(px(6.0)).bottom(px(6.0)));
            }
        }

        let name = item.name.clone();
        let tags: Vec<String> =
            item.tag_ids.iter().filter_map(|tag| self.app.library().tag(*tag).map(|tag| tag.name.clone())).collect();
        let body = if list {
            div()
                .size_full()
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(4.0))
                .rounded(tokens.control_radius)
                .when(selected, |row| row.bg(tokens.selected))
                .when(!selected, |row| row.hover(|style| style.bg(tokens.hover)))
                .child(picture)
                .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                .child(column(tags.join(", "), 160.0, &tokens))
                .child(column(item.kind.label().to_string(), 48.0, &tokens))
                .child(column(format!("{} × {}", item.displayed_size().0, item.displayed_size().1), 100.0, &tokens))
                .child(column(format::size(item.file_size), 72.0, &tokens))
                .child(column(format::date(item.added_at), 140.0, &tokens))
        } else {
            let mut lines = div().flex().flex_col().pt(px(4.0)).overflow_hidden().h(px(caption));
            if info.name {
                lines = lines.child(div().h(px(20.0)).flex_none().truncate().child(name.clone()));
            }
            if info.tags {
                lines = lines.child(
                    div()
                        .h(px(18.0))
                        .flex_none()
                        .truncate()
                        .text_size(px(hyve_ui::size::TEXT_SMALL))
                        .text_color(tokens.muted)
                        .child(tags.join(" · ")),
                );
            }
            if info.colors {
                lines = lines.child(div().h(px(14.0)).flex_none().flex().gap(px(4.0)).items_center().children(
                    item.colors.iter().map(|color| {
                        div()
                            .size(px(9.0))
                            .rounded_full()
                            .border_1()
                            .border_color(tokens.border)
                            .bg(gpui_kit::rgb(color.rgb.to_u32()))
                    }),
                ));
            }
            div().size_full().flex().flex_col().child(picture).when(caption > 0.0, |body| body.child(lines)).when(
                selected,
                |body| {
                    body.child(
                        div()
                            .absolute()
                            .left(px(-3.0))
                            .top(px(-3.0))
                            .right(px(-3.0))
                            .h(px(picture_height + 6.0))
                            .border_2()
                            .border_color(tokens.accent)
                            .rounded(tokens.tile_radius + px(3.0)),
                    )
                },
            )
        };

        let ids = if selected { selected_ids.clone() } else { Rc::new(vec![id]) };
        let images: Vec<_> = std::iter::once(thumbnail)
            .chain(ids.iter().filter(|other| **other != id).take(2).map(|other| self.gallery.thumbnails.loaded(*other)))
            .flatten()
            .collect();
        let count = ids.len();
        let entity = cx.entity();
        let video = item.kind.is_video();

        self.tile_frame(frame)
            .id(("tile", id.0 as u64))
            .aria_label(name)
            .child(body)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.leave_field(window, cx);
                    this.press(id, event, cx);
                }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.clicked(id, event, window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.item_menu(id, event.position, window, cx);
                }),
            )
            .on_drag(DraggedItems(ids), move |_, grab, window, cx| {
                let origin = window.mouse_position();
                let images_for_return = images.clone();
                entity.update(cx, |this, _| {
                    this.gallery.narrow_to = None;
                    this.drag_started(images_for_return, count, origin);
                });
                Hyve::drag_stack_for(images.clone(), count, grab, cx)
            })
            .when(video, |tile| {
                tile.on_hover(
                    cx.listener(move |this, hovered: &bool, window, cx| this.video_hover(id, *hovered, window, cx)),
                )
            })
            .test_support()
            .into_any_element()
    }
}
