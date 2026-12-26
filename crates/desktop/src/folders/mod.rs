//! The folder cards page: a tabbed folder with three pictures peeking out, tilted a little.

use std::sync::Arc;

use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyElement, Context, ExternalPaths, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    RenderImage, SharedString, StatefulInteractiveElement, Styled, Window, base::TestSupportExt, div, img, px,
};
use hyve_core::{Destination, FolderId, ItemId, Orientation, View, shortcuts::Command};
use hyve_ui::{ImageStore, Tokens, icon, render_image};

use crate::{
    Hyve,
    gallery::drag::{DraggedItems, Target},
    search::browse::Page,
    shell::Metrics,
};

const CARD_WIDTH: f32 = 220.0;
const CARD_HEIGHT: f32 = 176.0;
const PHOTO: f32 = 96.0;
/// Room a tilted photo needs around itself.
const CANVAS: f32 = 112.0;
const TILTS: [i8; 3] = [-7, 2, 8];

pub(crate) struct Covers(ImageStore<(ItemId, Orientation, i8)>);

impl Default for Covers {
    fn default() -> Self {
        Self(ImageStore::new(64 * 1024 * 1024))
    }
}

/// A square crop of the picture, turned by `degrees` on a transparent canvas, drawn at 2x.
fn tilted(picture: &hyve_media::Picture, degrees: f32) -> Option<Arc<RenderImage>> {
    let (side, canvas) = ((PHOTO * 2.0) as usize, (CANVAS * 2.0) as usize);
    let (width, height) = (picture.width as usize, picture.height as usize);
    let crop = width.min(height) as f32;
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mut rgba = vec![0u8; canvas * canvas * 4];
    let half = side as f32 / 2.0;
    for y in 0..canvas {
        for x in 0..canvas {
            let (dx, dy) = (x as f32 + 0.5 - canvas as f32 / 2.0, y as f32 + 0.5 - canvas as f32 / 2.0);
            let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
            // One pixel of fade at the edge keeps the tilted border smooth.
            let coverage = (half - u.abs()).clamp(0.0, 1.0) * (half - v.abs()).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let sample = |offset: f32, extent: usize| {
                let position = (offset + half) / side as f32 * crop + (extent as f32 - crop) / 2.0;
                (position as usize).min(extent - 1)
            };
            let from = (sample(v, height) * width + sample(u, width)) * 4;
            let to = (y * canvas + x) * 4;
            rgba[to..to + 3].copy_from_slice(&picture.rgba[from..from + 3]);
            rgba[to + 3] = (picture.rgba[from + 3] as f32 * coverage) as u8;
        }
    }
    render_image(canvas as u32, canvas as u32, rgba)
}

impl Hyve {
    fn cover(&mut self, id: ItemId, tilt: i8, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let item = self.app.item(id)?;
        let key = (id, item.orientation, tilt);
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
                tilted(&picture, tilt as f32)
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
        let covers = library.folder_covers(folder, 3);
        let photos: Vec<AnyElement> = covers
            .into_iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let image = self.cover(id, TILTS[index], cx)?;
                Some(
                    img(image)
                        .absolute()
                        .left(px(14.0 + index as f32 * 40.0))
                        .top(px(if index == 1 { 14.0 } else { 20.0 }))
                        .w(px(CANVAS))
                        .h(px(CANVAS))
                        .into_any_element(),
                )
            })
            .collect();
        let detail = if tags.is_empty() {
            format!("{count} item{}", if count == 1 { "" } else { "s" })
        } else {
            format!("{count} item{} · {}", if count == 1 { "" } else { "s" }, tags.join(", "))
        };
        let back = tokens.selected;

        div()
            .id(("card", folder.0 as u64))
            .relative()
            .w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .flex_none()
            .rounded(tokens.panel_radius)
            .aria_label(SharedString::from(name.clone()))
            .hover(|style| style.shadow_lg())
            // The tab and the back of the folder.
            .child(div().absolute().left_0().top_0().w(px(84.0)).h(px(20.0)).rounded_t(tokens.control_radius).bg(back))
            .child(div().absolute().left_0().right_0().top(px(12.0)).bottom_0().rounded(tokens.panel_radius).bg(back))
            .children(photos)
            // The front, see-through but solid enough to read.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(74.0))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .px(px(14.0))
                    .rounded(tokens.panel_radius)
                    .bg(tokens.popover.alpha_scaled(0.93))
                    .border_1()
                    .border_color(tokens.border)
                    .child(div().truncate().text_size(px(hyve_ui::size::TEXT)).child(name))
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
            .child(div().flex().flex_wrap().gap(px(16.0)).p(px(16.0)).children(cards).child(new_card))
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
