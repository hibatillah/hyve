//! How the gallery looks and behaves, with a preview of the choices.

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px, rgb,
};
use hyve_core::settings::{ImageFit, ViewMode};
use hyve_ui::Tokens;

use super::{Row, Section};
use crate::Hyve;

/// Name, tag, width over height, rating, and colors of the preview's sample items.
const SAMPLES: [(&str, &str, f32, usize, [u32; 3]); 3] = [
    ("Harbor", "travel", 1.5, 4, [0x2f6690, 0x81c3d7, 0xd9dcd6]),
    ("Poster", "print", 0.7, 5, [0xd1495b, 0xedae49, 0x30303a]),
    ("Meadow", "nature", 1.0, 3, [0x386641, 0xa7c957, 0xf2e8cf]),
];

impl Hyve {
    fn browsing_preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let settings = self.app.settings();
        let info = settings.item_info;
        let mode = settings.view_mode;
        let small = |text: String| {
            div().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).truncate().child(text)
        };
        let items = SAMPLES.into_iter().map(|(name, tag, ratio, rating, colors)| {
            const BOX: f32 = 100.0;
            let (frame_width, frame_height) = match mode {
                ViewMode::Grid => (BOX, BOX),
                ViewMode::Masonry => (BOX, (BOX / ratio).min(130.0)),
                ViewMode::List => (40.0, 40.0),
            };
            // Fit shows the whole picture inside the square; Fill crops it to the square.
            let fit = mode == ViewMode::Grid && settings.image_fit == ImageFit::Fit;
            let (width, height) = if !fit {
                (frame_width, frame_height)
            } else if ratio > 1.0 {
                (frame_width, frame_height / ratio)
            } else {
                (frame_width * ratio, frame_height)
            };
            let picture =
                div().w(px(frame_width)).h(px(frame_height)).flex().flex_none().items_center().justify_center().child(
                    div().relative().w(px(width)).h(px(height)).rounded(tokens.tile_radius).bg(rgb(colors[0])).when(
                        info.format_badge && mode != ViewMode::List,
                        |picture| {
                            picture.child(
                                div()
                                    .absolute()
                                    .left(px(4.0))
                                    .bottom(px(4.0))
                                    .px(px(4.0))
                                    .rounded(px(4.0))
                                    .bg(gpui_kit::rgba(0x000000a6))
                                    .text_color(rgb(0xffffff))
                                    .text_size(px(10.0))
                                    .child("PNG"),
                            )
                        },
                    ),
                );
            let lines = div()
                .flex()
                .flex_col()
                .min_w_0()
                .w(px(if mode == ViewMode::List { 220.0 } else { BOX }))
                .when(info.name || mode == ViewMode::List, |lines| lines.child(div().truncate().child(name)))
                .when(info.tags, |lines| lines.child(small(tag.to_string())))
                .when(info.colors, |lines| {
                    lines.child(div().h(px(16.0)).flex().items_center().children(colors.into_iter().enumerate().map(
                        |(index, color)| {
                            div()
                                .size(px(12.0))
                                .rounded_full()
                                .border_1()
                                .border_color(tokens.surface)
                                .bg(rgb(color))
                                .when(index > 0, |dot| dot.ml(px(-4.0)))
                        },
                    )))
                })
                .when(info.rating, |lines| lines.child(small("★".repeat(rating))));
            div()
                .flex()
                .gap(px(if mode == ViewMode::List { 10.0 } else { 4.0 }))
                .when(mode == ViewMode::List, |item| item.items_center())
                .when(mode != ViewMode::List, |item| item.flex_col())
                .child(picture)
                .child(lines)
        });
        div()
            .id("browse-preview")
            .flex()
            .justify_center()
            .gap(px(14.0))
            .min_h(px(200.0))
            .when(mode == ViewMode::List, |preview| preview.flex_col().justify_start().items_center())
            .children(items)
            .into_any_element()
    }

    pub(super) fn browsing_page(&mut self, cx: &mut Context<Self>) -> Vec<Section> {
        let tokens = Tokens::get(cx);
        let settings = self.app.settings().clone();
        let preview = self.browsing_preview(cx);
        let views = div().flex().gap(px(10.0)).children(
            [ViewMode::Grid, ViewMode::Masonry, ViewMode::List].map(|mode| self.view_picture(mode, &tokens, cx)),
        );
        let fit = self.choices(
            "browse-fit",
            settings.image_fit,
            &[("Fill", ImageFit::Fill), ("Fit", ImageFit::Fit)],
            |this, value, _, cx| this.save(cx, |settings| settings.image_fit = value),
            cx,
        );
        let info = settings.item_info;
        let name = self.switch(
            "browse-name",
            "Show name",
            info.name,
            |this, value, _, cx| this.save(cx, |s| s.item_info.name = value),
            cx,
        );
        let tags = self.switch(
            "browse-tags",
            "Show tags",
            info.tags,
            |this, value, _, cx| this.save(cx, |s| s.item_info.tags = value),
            cx,
        );
        let colors = self.switch(
            "browse-colors",
            "Show colors",
            info.colors,
            |this, value, _, cx| this.save(cx, |s| s.item_info.colors = value),
            cx,
        );
        let badge = self.switch(
            "browse-format",
            "Show format badge",
            info.format_badge,
            |this, value, _, cx| this.save(cx, |s| s.item_info.format_badge = value),
            cx,
        );
        let rating = self.switch(
            "browse-rating",
            "Show rating",
            info.rating,
            |this, value, _, cx| this.save(cx, |s| s.item_info.rating = value),
            cx,
        );
        let autoplay = self.switch(
            "autoplay",
            "Play videos on hover",
            settings.autoplay_video,
            |this, value, _, cx| this.save(cx, |s| s.autoplay_video = value),
            cx,
        );
        let subfolders = self.switch(
            "include-subfolders",
            "Include subfolders",
            settings.include_subfolders,
            |this, value, _, cx| {
                this.save(cx, |s| s.include_subfolders = value);
                this.changed(cx);
            },
            cx,
        );
        vec![
            Section::new("Preview", vec![Row::content(preview)]),
            Section::new(
                "View",
                vec![
                    Row::content(views).keywords("view grid masonry list"),
                    Row::new("Images in Grid", fit).detail("Fill crops to equal squares; Fit shows the whole picture."),
                ],
            ),
            Section::new(
                "Under each item",
                vec![
                    Row::new("Name", name),
                    Row::new("Tags", tags),
                    Row::new("Colors", colors),
                    Row::new("Format badge", badge),
                    Row::new("Rating", rating),
                ],
            ),
            Section::new(
                "Behavior",
                vec![
                    Row::new("Play videos on hover", autoplay).detail("Muted."),
                    Row::new("Show subfolder items in a folder", subfolders),
                ],
            ),
        ]
    }
}
