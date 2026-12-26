//! The preview: the picture alone over a dim background, grown out of its tile, with zoom and pan.
//! Videos get Hyve's own controls. Muted hover playback in the gallery lives here too.

mod hover;
mod video;
pub(crate) use hover::HoverVideo;
use video::Video;

use std::{sync::Arc, time::Instant};

use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ObjectFit,
    ParentElement, Pixels, Point, RenderImage, ScrollEvent, StatefulInteractiveElement, Styled, StyledImage, Window,
    base::TestSupportExt, deferred, div, img, prelude::FluentBuilder, px, rgb, rgba,
};
use hyve_app::Source;
use hyve_core::{ItemId, MediaKind, Orientation, shortcuts::Command};
use hyve_layout::Rect;
use hyve_player::Player;
use hyve_ui::{Tokens, motion, render_image, widgets};

use crate::{Hyve, shell::Metrics};

const LONGEST_SIDE: u32 = 4096;
const MARGIN: f32 = 48.0;
const TOP: f32 = 56.0;
const CONTROLS: f32 = 56.0;
const MAXIMUM_ZOOM: f32 = 16.0;

pub(crate) struct Preview {
    pub id: ItemId,
    opened: Instant,
    closing: Option<Instant>,
    /// The tile it grew from.
    from: Option<Rect>,
    /// The picture at full size, once read.
    decoded: Option<Arc<hyve_media::Picture>>,
    full: Option<(Orientation, Arc<RenderImage>)>,
    /// A small blurred copy of the picture, stretched behind it.
    backdrop: Option<Arc<RenderImage>>,
    /// Animated GIF and WebP keep their own frames and are not turned.
    animated: bool,
    zoom: f32,
    pan: (f32, f32),
    panning: Option<Point<Pixels>>,
    video: Option<Video>,
    problem: Option<String>,
    serial: u64,
}

fn player_source(source: Source) -> String {
    match source {
        Source::File(path) => path.to_string_lossy().into_owned(),
        Source::Url(url) => url,
    }
}

impl Hyve {
    pub(crate) fn open_preview(&mut self, id: ItemId, window: &mut Window, cx: &mut Context<Self>) {
        if self.app.item(id).is_none() {
            return;
        }
        self.hover_video_stop();
        self.menu = None;
        self.view_menu = None;
        window.focus(&self.focus, cx);
        self.selection.only(id);
        self.inspector.invalidate();
        let from = self.gallery.screen_rect(id);
        self.drop_preview(window);
        self.preview = Some(Preview {
            id,
            opened: Instant::now(),
            closing: None,
            from,
            decoded: None,
            full: None,
            backdrop: None,
            animated: false,
            zoom: 1.0,
            pan: (0.0, 0.0),
            panning: None,
            video: None,
            problem: None,
            serial: 0,
        });
        self.load_preview(cx);
        cx.notify();
    }

    /// Switches the open preview to another item without the opening animation.
    pub(crate) fn preview_show(&mut self, id: ItemId, window: &mut Window, cx: &mut Context<Self>) {
        self.open_preview(id, window, cx);
        if let Some(preview) = &mut self.preview {
            preview.opened = Instant::now() - motion::PREVIEW;
            preview.from = None;
        }
    }

    fn drop_preview(&mut self, window: &mut Window) {
        if let Some(preview) = self.preview.take() {
            if let Some((_, image)) = preview.full {
                let _ = window.drop_image(image);
            }
            if let Some(image) = preview.backdrop {
                let _ = window.drop_image(image);
            }
            if let Some(image) = preview.video.and_then(|video| video.frame) {
                let _ = window.drop_image(image);
            }
        }
    }

    pub(crate) fn close_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.preview.as_ref().map(|preview| preview.id) else { return };
        if !self.gallery.animate {
            self.drop_preview(window);
        } else if let Some(preview) = &mut self.preview {
            preview.closing.get_or_insert_with(Instant::now);
            preview.from = self.gallery.screen_rect(id);
            preview.video.iter().for_each(|video| video.player.pause());
        }
        self.gallery.reveal(id);
        self.gallery.invalidate();
        cx.notify();
    }

    pub(crate) fn preview_is_video(&self) -> bool {
        self.preview.as_ref().is_some_and(|preview| preview.video.is_some())
    }

    /// What the preview shows, for tests.
    pub fn previewing(&self) -> Option<ItemId> {
        self.preview.as_ref().filter(|preview| preview.closing.is_none()).map(|preview| preview.id)
    }

    pub(crate) fn preview_step(&mut self, step: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.previewing() else { return };
        let Some(index) = self.order.iter().position(|other| *other == id) else { return };
        let next = index.saturating_add_signed(step).min(self.order.len() - 1);
        if next != index {
            self.preview_show(self.order[next], window, cx);
        }
    }

    fn load_preview(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = &mut self.preview else { return };
        let id = preview.id;
        let Some(item) = self.app.item(id) else { return };
        let (kind, key, orientation) = (item.kind, item.storage_key(), item.orientation);
        self.mark_opened(id);
        if kind == MediaKind::Mp4 {
            let settings = self.app.settings();
            let (volume, muted) = (settings.video_volume, settings.video_muted);
            let opened = self.app.source(id).and_then(|source| Player::open(&player_source(source)));
            let Some(preview) = &mut self.preview else { return };
            match opened {
                Ok(player) => {
                    player.set_volume(volume);
                    player.set_muted(muted);
                    player.play();
                    preview.video = Some(Video { player, frame: None, scrubbing: None });
                }
                Err(error) => preview.problem = Some(format!("{error:#}")),
            }
            return;
        }
        let storage = self.app.storage();
        let load = cx.background_spawn(async move {
            let path = storage.open(&key)?;
            if matches!(kind, MediaKind::Gif | MediaKind::Webp) {
                let frames = hyve_media::decode_frames(&path, 2048)?;
                if !frames.is_empty() {
                    let backdrop = frames.first().and_then(|frame| blurred(&frame.picture));
                    return anyhow::Ok((None, animation(frames), backdrop, true));
                }
            }
            let picture = Arc::new(hyve_media::decode(&path, LONGEST_SIDE)?);
            let image = turned(&picture, orientation);
            let backdrop = blurred(&picture);
            anyhow::Ok((Some(picture), image, backdrop, false))
        });
        cx.spawn(async move |this, cx| {
            let result = load.await;
            let _ = this.update(cx, |this, cx| {
                let Some(preview) = this.preview.as_mut().filter(|preview| preview.id == id) else { return };
                match result {
                    Ok((picture, image, backdrop, animated)) => {
                        preview.backdrop = backdrop;
                        preview.decoded = picture;
                        preview.full = image.map(|image| (orientation, image));
                        preview.animated = animated;
                    }
                    Err(error) => preview.problem = Some(format!("{error:#}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Rotate and flip show at once from the picture already in memory.
    fn turn_preview(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = &mut self.preview else { return };
        let Some(wanted) = self.app.item(preview.id).map(|item| item.orientation) else { return };
        let (Some(picture), Some((shown, _))) = (preview.decoded.clone(), &preview.full) else { return };
        if *shown == wanted || preview.animated {
            return;
        }
        preview.serial += 1;
        let (serial, id) = (preview.serial, preview.id);
        let load = cx.background_spawn(async move { turned(&picture, wanted) });
        cx.spawn(async move |this, cx| {
            let image = load.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(preview) = this.preview.as_mut().filter(|p| p.id == id && p.serial == serial)
                    && let Some(image) = image
                {
                    preview.full = Some((wanted, image));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn preview_zoom(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) {
        let size = window.viewport_size();
        let center = gpui_kit::point(size.width / 2.0, size.height / 2.0);
        self.zoom_around(factor, center, window, cx);
    }

    /// Zooms while keeping the point under `at` still.
    fn zoom_around(&mut self, factor: f32, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let size = window.viewport_size();
        let Some(preview) = &mut self.preview else { return };
        if preview.video.is_some() {
            return;
        }
        let zoom = (preview.zoom * factor).clamp(0.25, MAXIMUM_ZOOM);
        let ratio = zoom / preview.zoom;
        let from_center = (f32::from(at.x - size.width / 2.0), f32::from(at.y - size.height / 2.0));
        preview.pan = (
            from_center.0 - (from_center.0 - preview.pan.0) * ratio,
            from_center.1 - (from_center.1 - preview.pan.1) * ratio,
        );
        preview.zoom = zoom;
        if zoom <= 1.0 {
            preview.pan = (0.0, 0.0);
        }
        cx.notify();
    }

    pub(crate) fn preview_fit(&mut self, cx: &mut Context<Self>) {
        if let Some(preview) = &mut self.preview {
            preview.zoom = 1.0;
            preview.pan = (0.0, 0.0);
            cx.notify();
        }
    }

    pub(crate) fn preview_actual_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let metrics = self.metrics(window);
        let scale = window.scale_factor();
        let Some(preview) = &self.preview else { return };
        let Some(item) = self.app.item(preview.id) else { return };
        let (width, _) = item.displayed_size();
        let fit = fit_rect(item.displayed_size(), metrics.window, item.kind.is_video());
        let zoom = (width as f32 / scale / fit.width.max(1.0)).clamp(0.25, MAXIMUM_ZOOM);
        if let Some(preview) = &mut self.preview {
            preview.zoom = zoom;
            preview.pan = (0.0, 0.0);
            cx.notify();
        }
    }

    fn preview_pointer_moved(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = event.pressed_button == Some(MouseButton::Left);
        let Some(preview) = &mut self.preview else { return };
        if !held {
            preview.panning = None;
            preview.video.iter_mut().for_each(|video| video.scrubbing = None);
            return;
        }
        if let Some(last) = preview.panning {
            preview.pan.0 += f32::from(event.position.x - last.x);
            preview.pan.1 += f32::from(event.position.y - last.y);
            preview.panning = Some(event.position);
            cx.notify();
        }
        self.scrub(f32::from(event.position.x), window, cx);
    }

    pub(crate) fn render_preview(
        &mut self,
        metrics: &Metrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.turn_preview(cx);
        let id = self.preview.as_ref()?.id;
        let thumbnail = self.thumbnail(id, cx);
        let Some(item) = self.app.item(id) else {
            self.drop_preview(window);
            return None;
        };
        let (shown, is_video, name) = (item.displayed_size(), item.kind.is_video(), item.name.clone());
        let fit = fit_rect(shown, metrics.window, is_video);
        let scale = window.scale_factor();
        self.advance_video(((fit.width * scale) as u32, (fit.height * scale) as u32), window);

        let preview = self.preview.as_ref()?;
        let duration = motion::PREVIEW.as_secs_f32();
        let progress = match preview.closing {
            Some(since) => 1.0 - since.elapsed().as_secs_f32() / duration,
            None if self.gallery.animate => preview.opened.elapsed().as_secs_f32() / duration,
            None => 1.0,
        };
        if preview.closing.is_some() && progress <= 0.0 {
            self.drop_preview(window);
            cx.notify();
            return None;
        }
        if progress < 1.0 {
            window.request_animation_frame();
        }
        let eased = motion::ease_out(progress);
        let zoomed = Rect::new(
            metrics.window.0 / 2.0 + preview.pan.0 - fit.width * preview.zoom / 2.0,
            fit.y + fit.height / 2.0 + preview.pan.1 - fit.height * preview.zoom / 2.0,
            fit.width * preview.zoom,
            fit.height * preview.zoom,
        );
        let from = preview.from.unwrap_or_else(|| {
            Rect::new(
                zoomed.x + zoomed.width * 0.05,
                zoomed.y + zoomed.height * 0.05,
                zoomed.width * 0.9,
                zoomed.height * 0.9,
            )
        });
        let mix = |a: f32, b: f32| a + (b - a) * eased;
        let rect = Rect::new(
            mix(from.x, zoomed.x),
            mix(from.y, zoomed.y),
            mix(from.width, zoomed.width),
            mix(from.height, zoomed.height),
        );

        let image = preview
            .video
            .as_ref()
            .and_then(|video| video.frame.clone())
            .or_else(|| preview.full.as_ref().map(|(_, image)| image.clone()))
            .or(thumbnail);
        let backdrop = preview.backdrop.clone();
        // Over the blurred copy the dimming is lighter, so its colors come through.
        let dimming = if backdrop.is_some() { eased * 0.82 } else { eased };
        let problem = preview.problem.clone();
        let closing = preview.closing.is_some();
        let tokens = Tokens::get(cx);

        let picture = div()
            .id("preview-picture")
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.width))
            .h(px(rect.height))
            .aria_label(name.clone())
            .when_some(image, |holder, image| {
                holder.child(img(image).id("preview-image").size_full().object_fit(ObjectFit::Cover))
            })
            .when(!is_video, |holder| {
                holder.cursor_grab().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if event.click_count == 2 {
                            if this.preview.as_ref().is_some_and(|preview| preview.zoom > 1.0) {
                                this.preview_fit(cx);
                            } else if let Some(preview) = &mut this.preview {
                                preview.zoom = 2.5;
                                cx.notify();
                            }
                        } else if let Some(preview) = &mut this.preview {
                            preview.panning = Some(event.position);
                        }
                    }),
                )
            })
            .when(is_video, |holder| {
                holder.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.video_toggle(cx);
                    }),
                )
            })
            .test_support();

        let arrow =
            |id: &'static str, name: &'static str, label: &'static str, command: Command, cx: &mut Context<Self>| {
                widgets::icon_button(id, name, label, false, cx)
                    .absolute()
                    .top(px(metrics.window.1 / 2.0 - 18.0))
                    .size(px(36.0))
                    .rounded_full()
                    .bg(tokens.floating)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| this.run(command, window, cx)))
                    .test_support()
            };
        let previous =
            arrow("preview-previous", "chevron-left", "Previous item", Command::PreviousItem, cx).left(px(12.0));
        let next = arrow("preview-next", "chevron-right", "Next item", Command::NextItem, cx).right(px(12.0));
        let close = widgets::icon_button("preview-close", "arrow-left", "Close preview", false, cx)
            .absolute()
            .left(px(12.0))
            .top(px(12.0))
            .bg(tokens.floating)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.close_preview(window, cx)))
            .test_support();
        let controls = (!closing).then(|| self.video_controls(metrics.window, cx)).flatten();

        Some(
            deferred(
                div()
                    .id("preview")
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(metrics.window.0))
                    .h(px(metrics.window.1))
                    .overflow_hidden()
                    // The window buttons stay above and usable.
                    .when_some(backdrop, |layer, backdrop| {
                        layer.child(
                            img(backdrop).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).opacity(eased),
                        )
                    })
                    .child(div().absolute().inset_0().bg(tokens.scrim).opacity(dimming))
                    // Takes the mouse for the whole layer. Nothing above it may occlude, or drags stop
                    // reaching it. The window buttons stay above and usable.
                    .child(
                        div()
                            .id("preview-surface")
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .top(px(44.0))
                            .occlude()
                            .on_mouse_move(cx.listener(Self::preview_pointer_moved))
                            .on_mouse_up(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    if let Some(preview) = &mut this.preview {
                                        preview.panning = None;
                                        preview.video.iter_mut().for_each(|video| video.scrubbing = None);
                                        cx.notify();
                                    }
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| this.close_preview(window, cx)),
                            )
                            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                                cx.stop_propagation();
                                let delta = f32::from(event.delta.pixel_delta(px(40.0)).y);
                                this.zoom_around((delta / 400.0).exp(), event.position, window, cx);
                            }))
                            .test_support(),
                    )
                    .child(picture)
                    .when_some(problem, |layer, problem| {
                        layer.child(
                            div().absolute().left_0().right_0().bottom(px(90.0)).flex().justify_center().child(
                                div()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(tokens.control_radius)
                                    .bg(rgba(0x000000cc))
                                    .text_color(rgb(0xffffff))
                                    .child(problem),
                            ),
                        )
                    })
                    .child(close)
                    .child(previous)
                    .child(next)
                    .children(controls)
                    .test_support(),
            )
            .into_any_element(),
        )
    }
}

fn turned(picture: &hyve_media::Picture, orientation: Orientation) -> Option<Arc<RenderImage>> {
    if orientation.is_identity() {
        render_image(picture.width, picture.height, picture.rgba.clone())
    } else {
        let turned = hyve_media::orient(picture, orientation);
        render_image(turned.width, turned.height, turned.rgba)
    }
}

fn blurred(picture: &hyve_media::Picture) -> Option<Arc<RenderImage>> {
    let source = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(picture.width, picture.height, &picture.rgba[..])?;
    let longest = picture.width.max(picture.height).max(1);
    let side = |length: u32| (length * 64 / longest).max(1);
    let small = image::imageops::thumbnail(&source, side(picture.width), side(picture.height));
    let soft = image::imageops::fast_blur(&small, 5.0);
    render_image(soft.width(), soft.height(), soft.into_raw())
}

/// One image holding every frame of a GIF or WebP, which GPUI plays by itself.
fn animation(frames: Vec<hyve_media::Frame>) -> Option<Arc<RenderImage>> {
    let frames: Vec<image::Frame> = frames
        .into_iter()
        .filter_map(|frame| {
            let mut rgba = frame.picture.rgba;
            rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.swap(0, 2));
            let buffer = image::RgbaImage::from_raw(frame.picture.width, frame.picture.height, rgba)?;
            let delay = image::Delay::from_numer_denom_ms(frame.delay_millis.max(10), 1);
            Some(image::Frame::from_parts(buffer, 0, 0, delay))
        })
        .collect();
    (!frames.is_empty()).then(|| Arc::new(RenderImage::new(frames)))
}

/// The picture at "fit to screen": as large as fits, never enlarged past twice its pixels.
fn fit_rect(size: (u32, u32), window: (f32, f32), video: bool) -> Rect {
    let bottom = if video { CONTROLS + 24.0 } else { MARGIN / 2.0 };
    let area = Rect::new(MARGIN, TOP, (window.0 - MARGIN * 2.0).max(1.0), (window.1 - TOP - bottom).max(1.0));
    let (width, height) = (size.0.max(1) as f32, size.1.max(1) as f32);
    let scale = (area.width / width).min(area.height / height).min(2.0);
    let (width, height) = (width * scale, height * scale);
    Rect::new(area.x + (area.width - width) / 2.0, area.y + (area.height - height) / 2.0, width, height)
}
