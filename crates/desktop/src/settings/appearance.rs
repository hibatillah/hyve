//! Theme, accent, corners, interface size, translucency, and animation.

use gpui_kit::{
    Context, InteractiveElement, ParentElement, Rgba, SharedString, Stateful, StatefulInteractiveElement, Styled,
    base::TestSupportExt, div, px,
};
use hyve_core::settings::{Accent, Corners, INTERFACE_SIZES, ThemeChoice};
use hyve_platform::system;
use hyve_ui::Tokens;

use super::{Row, Section};
use crate::Hyve;

const ACCENT_NAMES: [&str; 8] = ["Blue", "Violet", "Pink", "Red", "Orange", "Green", "Teal", "Gray"];

/// A small picture with its name below, outlined when chosen.
fn picture_choice(
    id: (&'static str, usize),
    label: &'static str,
    chosen: bool,
    drawing: gpui_kit::Div,
    tokens: &Tokens,
) -> Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.0))
        .aria_label(label)
        .child(
            div()
                .p(px(3.0))
                .rounded(tokens.panel_radius)
                .border_2()
                .border_color(if chosen { tokens.accent } else { tokens.border })
                .child(drawing),
        )
        .child(
            div()
                .text_size(px(hyve_ui::size::TEXT_SMALL))
                .text_color(if chosen { tokens.accent } else { tokens.muted })
                .child(label),
        )
}

/// A window in miniature: sidebar, then two pictures.
fn miniature(dark: bool, width: f32, tokens: &Tokens) -> gpui_kit::Div {
    let theme = Tokens::new(dark, Accent::Blue, Corners::Rounded, false);
    let block = |color: Rgba| div().flex_1().h(px(34.0)).rounded(px(3.0)).bg(color);
    div()
        .w(px(width))
        .h(px(56.0))
        .flex()
        .gap(px(4.0))
        .p(px(4.0))
        .overflow_hidden()
        .rounded(tokens.control_radius)
        .bg(theme.content)
        .child(div().w(px(18.0)).h_full().flex_none().rounded(px(3.0)).bg(theme.sidebar))
        .child(div().flex_1().flex().gap(px(4.0)).child(block(theme.border_strong)).child(block(theme.border_strong)))
}

impl Hyve {
    pub(super) fn appearance_page(&mut self, cx: &mut Context<Self>) -> Vec<Section> {
        let tokens = Tokens::get(cx);
        let settings = self.app.settings().clone();
        let themes = [("Light", ThemeChoice::Light), ("Dark", ThemeChoice::Dark), ("System", ThemeChoice::System)];
        let themes = themes.into_iter().enumerate().map(|(index, (label, theme))| {
            let drawing = match theme {
                ThemeChoice::Light => miniature(false, 120.0, &tokens),
                ThemeChoice::Dark => miniature(true, 120.0, &tokens),
                // Half of each.
                ThemeChoice::System => {
                    div().flex().child(miniature(false, 60.0, &tokens)).child(miniature(true, 60.0, &tokens))
                }
            };
            picture_choice(("theme", index), label, settings.theme == theme, drawing, &tokens)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.save(cx, |settings| settings.theme = theme);
                    this.refresh_theme(window, cx);
                }))
                .test_support()
        });
        let themes = div().flex().gap(px(10.0)).children(themes.collect::<Vec<_>>());

        let accents = Accent::ALL.into_iter().enumerate().map(|(index, accent)| {
            let color = Tokens::new(tokens.dark, accent, settings.corners, false).accent;
            let chosen = settings.accent == accent;
            div()
                .id(("accent", index))
                .size(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(if chosen { color } else { gpui_kit::rgba(0x00000000) })
                .aria_label(SharedString::from(ACCENT_NAMES[index]))
                .child(div().size(px(18.0)).rounded_full().bg(color))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.save(cx, |settings| settings.accent = accent);
                    this.refresh_theme(window, cx);
                }))
                .test_support()
        });
        let accents = div().flex().flex_none().gap(px(4.0)).children(accents.collect::<Vec<_>>());

        let corners =
            [("Rounded", Corners::Rounded, 14.0), ("Subtle", Corners::Subtle, 6.0), ("Square", Corners::Square, 0.0)];
        let corners = corners.into_iter().enumerate().map(|(index, (label, corner, radius))| {
            // The top left corner of a box.
            let drawing = div().w(px(52.0)).h(px(36.0)).flex().items_end().justify_end().child(
                div()
                    .w(px(36.0))
                    .h(px(24.0))
                    .border_t_2()
                    .border_l_2()
                    .border_color(tokens.foreground)
                    .rounded_tl(px(radius)),
            );
            picture_choice(("corners", index), label, settings.corners == corner, drawing, &tokens)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.save(cx, |settings| settings.corners = corner);
                    this.refresh_theme(window, cx);
                }))
                .test_support()
        });
        let corners = div().flex().flex_none().gap(px(8.0)).children(corners.collect::<Vec<_>>());

        let size = self.choices(
            "interface-size",
            settings.interface_size,
            &INTERFACE_SIZES,
            |this, value, _, cx| this.save(cx, |settings| settings.interface_size = value),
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
            "Menus and popovers blur what is behind them."
        } else {
            "Off while transparency effects are off in Windows."
        };
        let animation_detail = if system::animations_enabled() {
            "Items glide to their new places."
        } else {
            "Off while animation effects are off in Windows."
        };
        vec![
            Section::new("Theme", vec![Row::content(themes).keywords("theme")]),
            Section::new(
                "Style",
                vec![
                    Row::new("Accent color", accents),
                    Row::new("Corners", corners),
                    Row::new("Interface size", size)
                        .detail("Ctrl+scroll still changes the grid.")
                        .keywords("zoom scale"),
                ],
            ),
            Section::new(
                "Effects",
                vec![
                    Row::new("Translucent", translucent).detail(translucent_detail).keywords("blur glass"),
                    Row::new("Animation", animation).detail(animation_detail).keywords("motion"),
                ],
            ),
        ]
    }
}
