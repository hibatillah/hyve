//! Hyve's own video controls: play, seek, buffered ranges, and volume.

use crate::Hyve;
use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, RenderImage,
    StatefulInteractiveElement, Styled, Window, base::TestSupportExt, div, px,
};
use hyve_player::Player;
use hyve_ui::{Tokens, format, images::bgra_image, widgets};
use std::sync::Arc;

use super::*;

pub(crate) struct Video {
    pub(super) player: Player,
    pub(super) frame: Option<Arc<RenderImage>>,
    pub(super) scrubbing: Option<Slider>,
}

/// Which video control is being dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slider {
    Position,
    Volume,
}

/// Where the track and volume sit inside the control bar.
struct Bar {
    left: f32,
    top: f32,
    width: f32,
    track: (f32, f32),
    volume: (f32, f32),
}

fn bar(window: (f32, f32)) -> Bar {
    let width = (window.0 - MARGIN * 2.0).clamp(360.0, 760.0);
    let left = (window.0 - width) / 2.0;
    let top = window.1 - CONTROLS - 12.0;
    // play 40, time 48 | track | length 48, mute 32, volume 80, padding
    Bar { left, top, width, track: (left + 96.0, width - 96.0 - 188.0), volume: (left + width - 100.0, 80.0) }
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

    pub(super) fn scrub(&mut self, x: f32, window: &mut Window, cx: &mut Context<Self>) {
        let size = window.viewport_size();
        let bar = bar((f32::from(size.width), f32::from(size.height)));
        let Some(video) = self.preview.as_ref().and_then(|preview| preview.video.as_ref()) else { return };
        match video.scrubbing {
            Some(Slider::Position) => {
                let part = ((x - bar.track.0) / bar.track.1).clamp(0.0, 1.0) as f64;
                video.player.seek(part * video.player.duration());
            }
            Some(Slider::Volume) => {
                let volume = ((x - bar.volume.0) / bar.volume.1).clamp(0.0, 1.0);
                video.player.set_volume(volume);
                video.player.set_muted(volume == 0.0);
                self.save(cx, |settings| {
                    settings.video_volume = volume;
                    settings.video_muted = volume == 0.0;
                });
            }
            None => return,
        }
        cx.notify();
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
        let track_width = bar.track.1;
        let part = |seconds: f64| ((seconds / duration).clamp(0.0, 1.0) as f32) * track_width;
        let buffered: Vec<AnyElement> = player
            .buffered()
            .into_iter()
            .map(|(start, end)| {
                div()
                    .absolute()
                    .left(px(part(start)))
                    .top(px(11.0))
                    .h(px(4.0))
                    .w(px((part(end) - part(start)).max(0.0)))
                    .rounded_full()
                    .bg(tokens.border_strong)
                    .into_any_element()
            })
            .collect();
        let time = |seconds: f64| format::duration((seconds.max(0.0) * 1000.0) as u64);
        let start_drag = |slider: Slider| {
            move |this: &mut Hyve, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Hyve>| {
                cx.stop_propagation();
                if let Some(video) = this.preview.as_mut().and_then(|preview| preview.video.as_mut()) {
                    video.scrubbing = Some(slider);
                }
                this.scrub(f32::from(event.position.x), window, cx);
            }
        };
        let track = div()
            .id("video-track")
            .relative()
            .w(px(track_width))
            .h(px(26.0))
            .aria_label("Seek")
            .child(div().absolute().left_0().right_0().top(px(11.0)).h(px(4.0)).rounded_full().bg(tokens.selected))
            .children(buffered)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(11.0))
                    .h(px(4.0))
                    .w(px(part(position)))
                    .rounded_full()
                    .bg(tokens.accent),
            )
            .child(
                div()
                    .absolute()
                    .left(px(part(position) - 6.0))
                    .top(px(7.0))
                    .size(px(12.0))
                    .rounded_full()
                    .bg(tokens.accent),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(start_drag(Slider::Position)))
            .test_support();
        let level = if muted { 0.0 } else { volume };
        let volume_track = div()
            .id("video-volume")
            .relative()
            .w(px(bar.volume.1))
            .h(px(26.0))
            .aria_label("Volume")
            .child(div().absolute().left_0().right_0().top(px(11.0)).h(px(4.0)).rounded_full().bg(tokens.selected))
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(11.0))
                    .h(px(4.0))
                    .w(px(bar.volume.1 * level))
                    .rounded_full()
                    .bg(tokens.foreground),
            )
            .on_mouse_down(MouseButton::Left, cx.listener(start_drag(Slider::Volume)))
            .test_support();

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
                .child(div().w(px(48.0)).text_size(px(12.0)).child(time(position)))
                .child(track)
                .child(div().w(px(56.0)).flex().justify_center().text_size(px(12.0)).child(time(duration)))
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
