//! The folder cards page: a tabbed folder with three pictures peeking out, tilted a little.

use std::sync::Arc;

use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyElement, Context, ExternalPaths, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, RenderImage, SharedString, StatefulInteractiveElement, Styled, Window, base::TestSupportExt, div,
    img, px,
};
use hyve_core::{Destination, FolderId, ItemId, Orientation, TagId, View, shortcuts::Command};
use hyve_ui::{ImageStore, Tokens, icon, render_image, widgets};

use crate::{
    Hyve,
    gallery::drag::{DraggedItems, Target},
    search::browse::Page,
    shell::Metrics,
};

const CARD_WIDTH: f32 = 240.0;
const CARD_HEIGHT: f32 = 200.0;
/// Room a tilted picture needs around itself.
pub(crate) const PAD: f32 = 8.0;
/// The three pictures peeking out of a card: left, top, width, degrees. The newest, in the middle, is first.
const PEEKS: [(f32, f32, f32, i8); 3] = [(69.0, 24.0, 94.0, 0), (14.0, 34.0, 81.0, -2), (149.0, 32.0, 76.0, 3)];
const PEEK_HEIGHT: f32 = 100.0;

pub(crate) struct Covers(pub(crate) ImageStore<(ItemId, Orientation, i8, u32, u32)>);

impl Default for Covers {
    fn default() -> Self {
        Self(ImageStore::new(64 * 1024 * 1024))
    }
}

/// The picture cropped to `width` by `height` with round corners, turned by `degrees`, drawn at 2x
/// on a transparent canvas `PAD` larger on every side.
pub(crate) fn tilted(picture: &hyve_media::Picture, degrees: f32, width: u32, height: u32) -> Option<Arc<RenderImage>> {
    let (card_width, card_height) = (width as f32 * 2.0, height as f32 * 2.0);
    let columns = ((width as f32 + PAD * 2.0) * 2.0) as usize;
    let rows = ((height as f32 + PAD * 2.0) * 2.0) as usize;
    let (source_width, source_height) = (picture.width as usize, picture.height as usize);
    // Source pixels per canvas pixel, so the crop covers the card.
    let step = (source_width as f32 / card_width).min(source_height as f32 / card_height);
    let radius = card_width.min(card_height) * 0.09;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut rgba = vec![0u8; columns * rows * 4];
    for y in 0..rows {
        for x in 0..columns {
            let (dx, dy) = (x as f32 + 0.5 - columns as f32 / 2.0, y as f32 + 0.5 - rows as f32 / 2.0);
            let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
            // Distance outside a rounded rectangle; one pixel of fade keeps the edge smooth.
            let (qx, qy) = (u.abs() - card_width / 2.0 + radius, v.abs() - card_height / 2.0 + radius);
            let outside = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
            let coverage = (0.5 - outside).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let sample =
                |offset: f32, extent: usize| ((offset * step + extent as f32 / 2.0).max(0.0) as usize).min(extent - 1);
            let from = (sample(v, source_height) * source_width + sample(u, source_width)) * 4;
            let to = (y * columns + x) * 4;
            rgba[to..to + 3].copy_from_slice(&picture.rgba[from..from + 3]);
            rgba[to + 3] = (picture.rgba[from + 3] as f32 * coverage) as u8;
        }
    }
    render_image(columns as u32, rows as u32, rgba)
}

impl Hyve {
    pub(crate) fn cover(
        &mut self,
        id: ItemId,
        tilt: i8,
        (width, height): (u32, u32),
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let item = self.app.item(id)?;
        let key = (id, item.orientation, tilt, width, height);
        if let Some(image) = self.covers.0.get(&key) {
            return Some(image);
        }
        if self.covers.0.loading() < 6 && self.covers.0.claim(&key) {
            let path = self.app.thumbnail_path(item);
            let orientation = item.orientation;
            let load = cx.background_spawn(async move {
                let bytes = std::fs::read(path).ok()?;
                let picture = hyve_media::Picture::decode_compact(&bytes).ok()?.fitted(320);
                let picture = hyve_media::orient(&picture, orientation);
                tilted(&picture, tilt as f32, width, height)
            });
            cx.spawn(async move |this, cx| {
                let image = load.await;
                let _ = this.update(cx, |this, cx| {
                    this.covers.0.finish(key, image);
                    cx.notify();
                });
            })
            .detach();
        }
        None
    }

    fn folder_card(&mut self, folder: FolderId, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let library = self.app.library();
        let name = library.folder_path(folder);
        let count = self.sidebar.stats.folder_count(folder);
        let tags: Vec<String> = library
            .folder_tags(folder, 3)
            .into_iter()
            .filter_map(|tag| library.tag(tag).map(|tag| tag.name.clone()))
            .collect();
        let covers = library.covers(View::Folder(folder), 3);
        let group = SharedString::from(format!("folder-card-{}", folder.0));
        let mut photos: Vec<AnyElement> = covers
            .into_iter()
            .zip(PEEKS)
            .filter_map(|(id, (left, top, width, tilt))| {
                let image = self.cover(id, tilt, (width as u32, PEEK_HEIGHT as u32), cx)?;
                Some(
                    div()
                        .absolute()
                        .left(px(left - PAD))
                        .top(px(top - PAD))
                        // The pictures rise out of the folder under the pointer.
                        .group_hover(group.clone(), |style| style.top(px(top - PAD - 10.0)))
                        .child(img(image).w(px(width + PAD * 2.0)).h(px(PEEK_HEIGHT + PAD * 2.0)))
                        .into_any_element(),
                )
            })
            .collect();
        // The middle picture is drawn last, on top of the two beside it.
        if !photos.is_empty() {
            photos.rotate_left(1);
        }
        let plural = if count == 1 { "" } else { "s" };
        let detail = if tags.is_empty() {
            format!("{count} item{plural}")
        } else {
            format!("{count} item{plural} · {}", tags.join(", "))
        };
        let paper = |part: gpui_kit::Div| part.absolute().bg(tokens.surface).border_1().border_color(tokens.border);

        div()
            .id(("card", folder.0 as u64))
            .group(group)
            .relative()
            .w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .flex_none()
            .rounded(tokens.panel_radius)
            .aria_label(SharedString::from(name.clone()))
            .hover(|style| style.shadow_lg())
            // The tab, then the body, then a patch that hides the line between them.
            .child(paper(div()).left_0().top_0().w(px(96.0)).h(px(24.0)).rounded_t(tokens.control_radius))
            .child(paper(div()).left_0().right_0().top(px(12.0)).bottom_0().rounded(tokens.panel_radius))
            .child(div().absolute().left(px(1.0)).top(px(11.0)).w(px(94.0)).h(px(3.0)).bg(tokens.surface))
            .children(photos)
            // The front, slightly see-through so the pictures show behind it.
            .child(
                paper(div())
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(94.0))
                    .flex()
                    .flex_col()
                    .justify_end()
                    .gap(px(2.0))
                    .px(px(16.0))
                    .pb(px(14.0))
                    .rounded(tokens.panel_radius)
                    .bg(tokens.surface.alpha_scaled(0.86))
                    .child(div().truncate().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(hyve_ui::size::TEXT_SMALL))
                            .text_color(tokens.muted)
                            .child(detail),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Items(View::Folder(folder)), cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let entries = this.folder_menu(folder);
                    this.open_menu(event.position, entries, cx);
                }),
            )
            .drag_over::<DraggedItems>(move |style, _, _, _| style.border_2().border_color(tokens.accent))
            .on_drop(cx.listener(move |this, items: &DraggedItems, window, cx| {
                cx.stop_propagation();
                this.drop_items(&items.0, Target::Folder(folder), window, cx);
            }))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_2().border_color(tokens.accent))
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                this.import_paths(paths.paths().to_vec(), Destination::folder(folder), window, cx);
            }))
            .test_support()
            .into_any_element()
    }

    pub(crate) fn render_tag_page(&mut self, metrics: &Metrics, cx: &mut Context<Self>) -> AnyElement {
        let tags: Vec<(TagId, String)> = self.app.library().tags.iter().map(|tag| (tag.id, tag.name.clone())).collect();
        let chips: Vec<AnyElement> = tags
            .into_iter()
            .map(|(tag, name)| {
                let count = self.sidebar.stats.tag_count(tag);
                widgets::chip(("tag-card", tag.0 as u64), format!("{name}  {count}"), cx)
                    .h(px(hyve_ui::size::CONTROL))
                    .on_click(cx.listener(move |this, _, _, cx| this.go(Page::Items(View::Tag(tag)), cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let entries = this.tag_menu(tag);
                            this.open_menu(event.position, entries, cx);
                        }),
                    )
                    .test_support()
                    .into_any_element()
            })
            .collect();
        let new_tag = widgets::button("new-tag-card", "New tag", false, cx)
            .on_click(cx.listener(|this, _, window, cx| this.ask_new_tag(window, cx)))
            .test_support();
        div()
            .id("tag-page")
            .w(px(metrics.gallery.width))
            .h(px(metrics.gallery.height))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .p(px(16.0))
                    .pt(px(metrics.top + 8.0))
                    .children(chips)
                    .child(new_tag),
            )
            .test_support()
            .into_any_element()
    }

    pub(crate) fn render_folder_page(
        &mut self,
        metrics: &Metrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::get(cx);
        self.covers.0.next_frame();
        let folders: Vec<FolderId> = {
            let library = self.app.library();
            library
                .children(None)
                .flat_map(|folder| {
                    std::iter::once(folder.id).chain(library.children(Some(folder.id)).map(|child| child.id))
                })
                .collect()
        };
        let cards: Vec<AnyElement> = folders.into_iter().map(|folder| self.folder_card(folder, cx)).collect();
        self.covers.0.evict(window, cx);
        let new_card = div()
            .id("new-folder-card")
            .w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT - 12.0))
            .mt(px(12.0))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .rounded(tokens.panel_radius)
            .border_2()
            .border_dashed()
            .border_color(tokens.border_strong)
            .text_color(tokens.muted)
            .hover(|style| style.bg(tokens.hover))
            .aria_label("New folder")
            .child(icon("folder-plus", 22.0))
            .child("New folder")
            .on_click(cx.listener(|this, _, window, cx| this.run(Command::NewFolder, window, cx)))
            .test_support();
        div()
            .id("folder-page")
            .w(px(metrics.gallery.width))
            .h(px(metrics.gallery.height))
            .overflow_y_scroll()
            .child(
                div().flex().flex_wrap().gap(px(16.0)).p(px(16.0)).pt(px(metrics.top)).children(cards).child(new_card),
            )
            .test_support()
            .into_any_element()
    }
}

trait AlphaScaled {
    fn alpha_scaled(self, factor: f32) -> Self;
}

impl AlphaScaled for gpui_kit::Rgba {
    fn alpha_scaled(self, factor: f32) -> Self {
        gpui_kit::Rgba { a: self.a * factor, ..self }
    }
}
