//! Hyve's own video controls: play, seek, buffered ranges, and volume.

use crate::Hyve;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderImage,
    StatefulInteractiveElement, Styled, Window, base::TestSupportExt, div, px,
};
use hyve_player::Player;
use hyve_ui::{Slider, Tokens, format, images::bgra_image, widgets};
use std::sync::Arc;

use super::*;

pub(crate) struct Video {
    pub(super) player: Player,
    pub(super) frame: Option<Arc<RenderImage>>,
    pub(super) scrubbing: Option<Scrub>,
}

/// Which video control is being dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scrub {
    Position,
    Volume,
}

/// Where the control bar sits, and the widths of its two sliders.
struct Bar {
    left: f32,
    top: f32,
    width: f32,
    track: f32,
    volume: f32,
}

fn bar(window: (f32, f32)) -> Bar {
    let width = (window.0 - MARGIN * 2.0).clamp(360.0, 760.0);
    let left = (window.0 - width) / 2.0;
    let top = window.1 - CONTROLS - 12.0;
    // play 40, time 48 | track | length 48, mute 32, volume 80, padding
    Bar { left, top, width, track: width - 96.0 - 188.0, volume: 80.0 }
}

impl Hyve {
    pub(crate) fn video_toggle(&mut self, cx: &mut Context<Self>) {
        let Some(video) = self.preview.as_ref().and_then(|preview| preview.video.as_ref()) else { return };
        if video.player.is_paused() || video.player.is_ended() {
            if video.player.is_ended() {
                video.player.seek(0.0);
            }
            video.player.play();
        } else {
            video.player.pause();
        }
        cx.notify();
    }

    pub(crate) fn video_mute(&mut self, cx: &mut Context<Self>) {
        let muted = !self.app.settings().video_muted;
        self.save(cx, |settings| settings.video_muted = muted);
        if let Some(video) = self.preview.as_ref().and_then(|preview| preview.video.as_ref()) {
            video.player.set_muted(muted);
        }
        cx.notify();
    }

    pub(crate) fn video_skip(&mut self, seconds: f64, cx: &mut Context<Self>) {
        let Some(video) = self.preview.as_ref().and_then(|preview| preview.video.as_ref()) else { return };
        let target = (video.player.position() + seconds).clamp(0.0, video.player.duration());
        video.player.seek(target);
        cx.notify();
    }

    /// Position and length in seconds, for tests.
    pub fn video_time(&self) -> Option<(f64, f64, bool)> {
        let video = self.preview.as_ref()?.video.as_ref()?;
        Some((video.player.position(), video.player.duration(), video.frame.is_some()))
    }

    /// `part` is where the slider was pressed or dragged to, from 0 to 1.
    fn scrub(&mut self, kind: Scrub, part: f32, cx: &mut Context<Self>) {
        let Some(video) = self.preview.as_mut().and_then(|preview| preview.video.as_mut()) else { return };
        video.scrubbing = Some(kind);
        match kind {
            Scrub::Position => video.player.seek(part as f64 * video.player.duration()),
            Scrub::Volume => {
                video.player.set_volume(part);
                video.player.set_muted(part == 0.0);
                self.save(cx, |settings| {
                    settings.video_volume = part;
                    settings.video_muted = part == 0.0;
                });
            }
        }
        cx.notify();
    }

    fn scrub_done(&mut self) {
        if let Some(video) = self.preview.as_mut().and_then(|preview| preview.video.as_mut()) {
            video.scrubbing = None;
        }
    }

    pub(super) fn video_controls(&mut self, window_size: (f32, f32), cx: &mut Context<Self>) -> Option<AnyElement> {
        let tokens = Tokens::get(cx);
        let settings = self.app.settings();
        let (volume, muted) = (settings.video_volume, settings.video_muted);
        let video = self.preview.as_ref()?.video.as_ref()?;
        let player = &video.player;
        let (position, duration) = (player.position(), player.duration().max(0.001));
        let playing = !player.is_paused() && !player.is_ended();
        let bar = bar(window_size);
        let part = |seconds: f64| (seconds / duration).clamp(0.0, 1.0) as f32;
        let buffered = player.buffered().into_iter().map(|(start, end)| (part(start), part(end))).collect();
        let time = |seconds: f64| format::duration((seconds.max(0.0) * 1000.0) as u64);
        let this = cx.entity();
        // A slider of one control: it reports 0 to 1 while dragged, then lets go.
        let slider = |id: &'static str, label: &'static str, value: f32, kind: Scrub| {
            let (moving, lifted) = (this.clone(), this.clone());
            Slider::new(id, label, value, move |part, _, cx| moving.update(cx, |this, cx| this.scrub(kind, part, cx)))
                .on_release(move |_, cx| lifted.update(cx, |this, _| this.scrub_done()))
        };
        let track = div()
            .w(px(bar.track))
            .child(slider("video-track", "Seek", part(position), Scrub::Position).marks(buffered));
        let level = if muted { 0.0 } else { volume };
        let volume_track = div()
            .w(px(bar.volume))
            .child(slider("video-volume", "Volume", level, Scrub::Volume).color(tokens.foreground));

        Some(
            div()
                .id("video-controls")
                .absolute()
                .left(px(bar.left))
                .top(px(bar.top))
                .w(px(bar.width))
                .h(px(44.0))
                .flex()
                .items_center()
                .rounded(tokens.panel_radius)
                .bg(tokens.popover)
                .text_color(tokens.foreground)
                .border_1()
                .border_color(tokens.border)
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div().w(px(48.0)).flex().justify_center().child(
                        widgets::icon_button(
                            "video-play",
                            if playing { "pause" } else { "play" },
                            if playing { "Pause" } else { "Play" },
                            false,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.video_toggle(cx)))
                        .test_support(),
                    ),
                )
                .child(div().w(px(48.0)).text_size(px(hyve_ui::size::TEXT_SMALL)).child(time(position)))
                .child(track)
                .child(
                    div()
                        .w(px(56.0))
                        .flex()
                        .justify_center()
                        .text_size(px(hyve_ui::size::TEXT_SMALL))
                        .child(time(duration)),
                )
                .child(
                    widgets::icon_button(
                        "video-mute",
                        if muted { "volume-x" } else { "volume-2" },
                        if muted { "Unmute" } else { "Mute" },
                        false,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.video_mute(cx)))
                    .test_support(),
                )
                .child(div().w(px(4.0)))
                .child(volume_track)
                .test_support()
                .into_any_element(),
        )
    }

    /// Pulls the newest video frame and frees the one it replaces.
    pub(super) fn advance_video(&mut self, limit: (u32, u32), window: &mut Window) {
        let Some(preview) = &mut self.preview else { return };
        let Some(video) = &mut preview.video else { return };
        match video.player.frame(limit) {
            Ok(Some(frame)) => {
                if let Some(old) = video.frame.take() {
                    let _ = window.drop_image(old);
                }
                video.frame = bgra_image(frame.width, frame.height, frame.bgra);
            }
            Ok(None) => {}
            Err(error) => preview.problem = Some(format!("{error:#}")),
        }
        if let Some(message) = video.player.error() {
            preview.problem = Some(message.to_string());
        }
        let busy = !video.player.is_paused() && !video.player.is_ended();
        if preview.problem.is_none() && (busy || video.player.is_seeking() || video.frame.is_none()) {
            window.request_animation_frame();
        }
    }
}
