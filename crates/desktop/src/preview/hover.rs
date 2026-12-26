//! A muted video playing on its tile while the pointer rests there.

use crate::Hyve;
use gpui_kit::{Context, RenderImage, Window};
use hyve_core::ItemId;
use hyve_player::Player;
use hyve_ui::{images::bgra_image, motion};
use std::sync::Arc;

use super::*;

/// A muted video playing on its tile while the pointer rests there.
#[derive(Default)]
pub(crate) struct HoverVideo {
    waiting: Option<ItemId>,
    playing: Option<(ItemId, Player, Option<Arc<RenderImage>>)>,
    /// Frames to free from the GPU at the next render.
    garbage: Vec<Arc<RenderImage>>,
}

impl Hyve {
    pub(crate) fn video_hover(&mut self, id: ItemId, hovered: bool, _: &mut Window, cx: &mut Context<Self>) {
        if !hovered {
            if self.hover.waiting == Some(id) || self.hover.playing.as_ref().is_some_and(|(other, ..)| *other == id) {
                self.hover_video_stop();
                cx.notify();
            }
            return;
        }
        if !self.app.settings().autoplay_video || self.preview.is_some() || cx.has_active_drag() {
            return;
        }
        self.hover.waiting = Some(id);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion::HOVER_PLAY).await;
            let _ = this.update(cx, |this, cx| {
                if this.hover.waiting != Some(id) {
                    return;
                }
                this.hover.waiting = None;
                match this.app.source(id).and_then(|source| Player::open(&player_source(source))) {
                    Ok(player) => {
                        player.set_muted(true);
                        player.set_looping(true);
                        player.play();
                        this.hover.playing = Some((id, player, None));
                        cx.notify();
                    }
                    Err(error) => log::warn!(target: "hyve", "hover playback: {error:#}"),
                }
            });
        })
        .detach();
    }

    pub(crate) fn hover_video_stop(&mut self) {
        self.hover.waiting = None;
        if let Some((_, _, Some(frame))) = self.hover.playing.take() {
            self.hover.garbage.push(frame);
        }
    }

    /// The frame to draw on a hovered video tile.
    pub(crate) fn hover_frame(&mut self, id: ItemId) -> Option<Arc<RenderImage>> {
        let (other, _, frame) = self.hover.playing.as_ref()?;
        if *other == id { frame.clone() } else { None }
    }

    pub(crate) fn advance_hover_video(&mut self, window: &mut Window) {
        for image in self.hover.garbage.drain(..) {
            let _ = window.drop_image(image);
        }
        let Some((_, player, shown)) = &mut self.hover.playing else { return };
        if let Ok(Some(frame)) = player.frame((640, 640)) {
            if let Some(old) = shown.take() {
                let _ = window.drop_image(old);
            }
            *shown = bgra_image(frame.width, frame.height, frame.bgra);
        }
        window.request_animation_frame();
    }
}
