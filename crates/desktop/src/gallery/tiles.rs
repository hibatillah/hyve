//! What each gallery tile draws, in Grid, Masonry, and List.

use crate::{
    Hyve,
    gallery::drag::DraggedItems,
    shell::{LIST_HEADER_HEIGHT, Metrics},
};
use gpui_kit::{
    Animation, AnimationExt, AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ObjectFit, ParentElement, StatefulInteractiveElement, Styled, StyledImage, base::TestSupportExt,
    div, prelude::FluentBuilder, px,
};
use hyve_core::{
    ItemId, View,
    settings::{ImageFit, ViewMode},
};
use hyve_layout::{Frame, Mode};
use hyve_ui::{Tokens, format, motion, widgets};
use std::{rc::Rc, sync::Arc, time::Duration};

use super::*;

const TAGS_WIDTH: f32 = 140.0;
const RATING_WIDTH: f32 = 72.0;
const FORMAT_WIDTH: f32 = 52.0;
const DIMENSIONS_WIDTH: f32 = 100.0;
const SIZE_WIDTH: f32 = 72.0;
const DATE_WIDTH: f32 = 100.0;

/// Which optional List columns fit.
struct Columns {
    tags: bool,
}

impl Columns {
    fn for_width(width: f32) -> Self {
        Self { tags: width >= 700.0 }
    }
}

pub(crate) fn stars(rating: u8) -> String {
    if rating == 0 { String::new() } else { "★".repeat(rating.into()) }
}

fn column(text: String, width: f32, tokens: &Tokens) -> gpui_kit::Div {
    div()
        .w(px(width))
        .flex_none()
        .truncate()
        .text_size(px(hyve_ui::size::TEXT_SMALL))
        .text_color(tokens.muted)
        .child(text)
}

const CARD: (f32, f32) = (72.0, 88.0);
const CARD_PAD: f32 = crate::folders::PAD;

/// Left, right, then middle card of the empty state.
pub(super) struct EmptyCards {
    dark: bool,
    images: [Arc<gpui_kit::RenderImage>; 3],
}

impl EmptyCards {
    fn new(tokens: &Tokens) -> Option<Self> {
        let card = |degrees: f32| {
            let (width, height) = (CARD.0 as u32 * 2, CARD.1 as u32 * 2);
            let channels = |color: gpui_kit::Rgba| [color.r, color.g, color.b, 1.0].map(|part| (part * 255.0) as u8);
            let (fill, edge) = (channels(tokens.surface_raised), channels(tokens.border_strong));
            let mut rgba = Vec::with_capacity((width * height * 4) as usize);
            for y in 0..height {
                for x in 0..width {
                    let border = x < 4 || y < 4 || x >= width - 4 || y >= height - 4;
                    rgba.extend_from_slice(if border { &edge } else { &fill });
                }
            }
            let picture = hyve_media::Picture { width, height, rgba };
            crate::folders::tilted(&picture, degrees, CARD.0 as u32, CARD.1 as u32)
        };
        Some(Self { dark: tokens.dark, images: [card(-9.0)?, card(9.0)?, card(0.0)?] })
    }
}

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
    pub(super) fn render_empty(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let (title, seed) = if self.browse.is_narrowed() {
            ("Nothing matches the search or filters", 0)
        } else {
            match self.browse.view() {
                Some(View::Trash) => ("Trash is empty", 1),
                Some(View::Inbox) => ("Inbox is empty", 2),
                Some(View::RecentlyUsed) => ("Nothing used yet", 3),
                _ => ("Drop files here, or press Ctrl+O to add them", 4),
            }
        };
        if self.gallery.empty_cards.as_ref().is_none_or(|cards| cards.dark != tokens.dark) {
            self.gallery.empty_cards = EmptyCards::new(&tokens);
        }
        let animate = self.gallery.animate;
        let cards = self.gallery.empty_cards.iter().flat_map(|cards| cards.images.clone()).enumerate().map(
            move |(index, image)| {
                // Left and right cards sit lower, under the middle one.
                let (left, top) = [(0.0, 10.0), (88.0, 10.0), (44.0, 0.0)][index];
                let card = div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .child(gpui_kit::img(image).w(px(CARD.0 + CARD_PAD * 2.0)).h(px(CARD.1 + CARD_PAD * 2.0)));
                if !animate {
                    return card.into_any_element();
                }
                let id = ("empty-card", seed * 8 + index);
                card.with_animation(id, Animation::new(Duration::from_millis(720)), move |card, progress| {
                    let fall = motion::ease_out(((progress - index as f32 * 0.18) / 0.6).clamp(0.0, 1.0));
                    card.top(px(top - (1.0 - fall) * 64.0)).opacity(fall)
                })
                .into_any_element()
            },
        );
        div()
            .id("empty")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .aria_label(title)
            .child(div().relative().w(px(176.0)).h(px(116.0)).children(cards))
            .child(div().text_color(tokens.muted).child(title))
            .test_support()
            .into_any_element()
    }

    /// The column titles of List, floating under the toolbar while rows scroll beneath.
    pub(super) fn render_list_header(&self, metrics: &Metrics, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let columns = Columns::for_width(metrics.gallery.width);
        let picture = self.gallery.layout.rects.first().map_or(32.0, |rect| rect.height - 8.0);
        let title = |text: &'static str, width: f32| column(text.to_string(), width, &tokens);
        div()
            .id("list-header")
            .absolute()
            .left(px(PAD))
            .right(px(PAD))
            .top(px(metrics.top - LIST_HEADER_HEIGHT - 2.0))
            .h(px(LIST_HEADER_HEIGHT))
            .flex()
            .items_center()
            .gap(px(12.0))
            .px(px(4.0))
            .rounded(tokens.control_radius)
            .bg(tokens.sidebar)
            .border_1()
            .border_color(tokens.border)
            .occlude()
            .child(div().w(px(picture)).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(hyve_ui::size::TEXT_SMALL))
                    .text_color(tokens.muted)
                    .child("Name"),
            )
            .when(columns.tags, |row| row.child(title("Tags", TAGS_WIDTH)).child(title("Rating", RATING_WIDTH)))
            .child(title("Format", FORMAT_WIDTH))
            .child(title("Dimensions", DIMENSIONS_WIDTH))
            .child(title("File size", SIZE_WIDTH))
            .child(title("Date added", DATE_WIDTH))
            .test_support()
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
            .top(px(self.gallery.top + frame.rect.y - self.gallery.scroll))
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
        let columns = Columns::for_width(self.gallery.laid_out.map_or(0.0, |options| options.width));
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
                .when(columns.tags, |row| {
                    row.child(column(tags.join(", "), TAGS_WIDTH, &tokens)).child(column(
                        stars(item.rating),
                        RATING_WIDTH,
                        &tokens,
                    ))
                })
                .child(column(item.kind.label().to_string(), FORMAT_WIDTH, &tokens))
                .child(column(
                    format!("{} × {}", item.displayed_size().0, item.displayed_size().1),
                    DIMENSIONS_WIDTH,
                    &tokens,
                ))
                .child(column(format::size(item.file_size), SIZE_WIDTH, &tokens))
                .child({
                    let exact = gpui_kit::SharedString::from(format::date(item.added_at));
                    column(format::relative(item.added_at, hyve_core::now_millis()), DATE_WIDTH, &tokens)
                        .id(("added", id.0 as u64))
                        .aria_label(exact.clone())
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(exact.clone()).build(window, cx)
                        })
                        .test_support()
                })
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
                // Overlapping circles, like a fanned palette.
                lines = lines.child(div().h(px(18.0)).flex_none().flex().items_center().children(
                    item.colors.iter().enumerate().map(|(index, color)| {
                        div()
                            .size(px(14.0))
                            .flex_none()
                            .when(index > 0, |dot| dot.ml(px(-5.0)))
                            .rounded_full()
                            .border_1()
                            .border_color(tokens.content)
                            .bg(gpui_kit::rgb(color.rgb.to_u32()))
                    }),
                ));
            }
            if info.rating {
                lines = lines.child(
                    div()
                        .h(px(18.0))
                        .flex_none()
                        .text_size(px(hyve_ui::size::TEXT_SMALL))
                        .text_color(tokens.muted)
                        .child(stars(item.rating)),
                );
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
