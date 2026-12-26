//! How the gallery looks and behaves.

use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use hyve_core::settings::{ImageFit, ViewMode};
use hyve_ui::Tokens;

use super::field;
use crate::Hyve;

impl Hyve {
    pub(super) fn browsing_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let settings = self.app.settings().clone();
        let view = self.choices(
            "browse-view",
            settings.view_mode,
            &[("Grid", ViewMode::Grid), ("Masonry", ViewMode::Masonry), ("List", ViewMode::List)],
            |this, value, _, cx| this.save(cx, |settings| settings.view_mode = value),
            cx,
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
        div()
            .flex()
            .flex_col()
            .child(field("View", "", view, &tokens))
            .child(field("Images in Grid", "Fill crops to equal squares; Fit shows the whole picture.", fit, &tokens))
            .child(field("Name under items", "", name, &tokens))
            .child(field("Tags under items", "", tags, &tokens))
            .child(field("Colors under items", "", colors, &tokens))
            .child(field("Format badge", "", badge, &tokens))
            .child(field("Play videos on hover", "Muted.", autoplay, &tokens))
            .child(field("Show subfolder items in a folder", "", subfolders, &tokens))
            .child(div().h(px(4.0)))
            .into_any_element()
    }
}
