//! Theme, accent, corners, translucency, and animation.

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    base::TestSupportExt, div, prelude::FluentBuilder, px,
};
use hyve_core::settings::{Accent, Corners, ThemeChoice};
use hyve_platform::system;
use hyve_ui::{Tokens, icon};

use super::field;
use crate::Hyve;

const ACCENT_NAMES: [&str; 8] = ["Blue", "Violet", "Pink", "Red", "Orange", "Green", "Teal", "Gray"];

impl Hyve {
    pub(super) fn appearance_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let settings = self.app.settings().clone();
        let theme = self.choices(
            "theme",
            settings.theme,
            &[("Light", ThemeChoice::Light), ("Dark", ThemeChoice::Dark), ("System", ThemeChoice::System)],
            |this, value, window, cx| {
                this.save(cx, |settings| settings.theme = value);
                this.refresh_theme(window, cx);
            },
            cx,
        );
        let accents = div().flex().flex_none().gap(px(6.0)).children(Accent::ALL.into_iter().enumerate().map(
            |(index, accent)| {
                let color = Tokens::new(tokens.dark, accent, settings.corners, false).accent;
                div()
                    .id(("accent", index))
                    .size(px(20.0))
                    .rounded_full()
                    .bg(color)
                    .flex()
                    .items_center()
                    .justify_center()
                    .aria_label(ACCENT_NAMES[index])
                    .when(settings.accent == accent, |swatch| {
                        swatch.child(icon("check", 12.0).text_color(hyve_ui::theme::on_accent(color)))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.save(cx, |settings| settings.accent = accent);
                        this.refresh_theme(window, cx);
                    }))
                    .test_support()
            },
        ));
        let corners = self.choices(
            "corners",
            settings.corners,
            &[("Rounded", Corners::Rounded), ("Subtle", Corners::Subtle), ("Square", Corners::Square)],
            |this, value, window, cx| {
                this.save(cx, |settings| settings.corners = value);
                this.refresh_theme(window, cx);
            },
            cx,
        );
        let translucent = self.switch(
            "translucent",
            "Translucent",
            settings.translucent,
            |this, value, window, cx| {
                this.save(cx, |settings| settings.translucent = value);
                this.refresh_theme(window, cx);
            },
            cx,
        );
        let animation = self.switch(
            "animation",
            "Animation",
            settings.animation,
            |this, value, window, cx| {
                this.save(cx, |settings| settings.animation = value);
                this.refresh_theme(window, cx);
            },
            cx,
        );
        let translucent_detail = if system::transparency_enabled() {
            "Sidebars let the desktop show through."
        } else {
            "Off while transparency effects are off in Windows."
        };
        let animation_detail = if system::animations_enabled() {
            "Items glide to their new places."
        } else {
            "Off while animation effects are off in Windows."
        };
        div()
            .flex()
            .flex_col()
            .child(field("Theme", "", theme, &tokens))
            .child(field("Accent color", "", accents, &tokens))
            .child(field("Corners", "", corners, &tokens))
            .child(field("Translucent", translucent_detail, translucent, &tokens))
            .child(field("Animation", animation_detail, animation, &tokens))
            .into_any_element()
    }
}
