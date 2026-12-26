//! Minimize, maximize, close, and the right sidebar toggle. Always at the same spot in the
//! top right corner: on the right sidebar's top row, or inside the toolbar when it is closed.

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    WindowControlArea, base::TestSupportExt, div, prelude::FluentBuilder, px, rgb,
};
use hyve_core::shortcuts::Command;
use hyve_ui::{Tokens, icon};

use crate::{
    Hyve,
    shell::{GAP, Metrics, TOOLBAR_HEIGHT},
};

const BUTTON: f32 = 34.0;
const HEIGHT: f32 = 30.0;
/// Distance from the top and right window edges to the drawn buttons, centered in the toolbar.
const INSET: f32 = GAP + (TOOLBAR_HEIGHT - HEIGHT) / 2.0;
/// Width of the four buttons side by side.
pub(crate) const ROW: f32 = BUTTON * 4.0;
/// Room the buttons take from the right edge.
pub(crate) const WIDTH: f32 = ROW + INSET;

impl Hyve {
    pub(crate) fn render_window_buttons(
        &self,
        metrics: &Metrics,
        fullscreen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::get(cx);
        // In full screen they stay out of the way until the pointer reaches the top edge.
        if fullscreen && !self.pointer_at_top {
            return div()
                .id("window-buttons-hotzone")
                .absolute()
                .top_0()
                .right_0()
                .w(px(metrics.window.0))
                .h(px(4.0))
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.pointer_at_top = true;
                        cx.notify();
                    }
                }))
                .into_any_element();
        }
        // Each button occludes, or the drag strip painted under it takes the click.
        let button = |id: &'static str, name: &'static str, label: &'static str, x: f32| {
            div()
                .id(id)
                .absolute()
                .left(px(x))
                .top(px(INSET))
                .w(px(BUTTON))
                .h(px(HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(tokens.control_radius)
                .hover(|style| style.bg(tokens.hover))
                .aria_label(label)
                .child(icon(name, 14.0))
        };
        let maximize_icon = if self.maximized { "copy" } else { "square" };
        div()
            .id("window-buttons")
            .absolute()
            .top_0()
            .right_0()
            .w(px(WIDTH))
            .h(px(INSET + HEIGHT))
            // The preview behind them is black in both themes.
            .when(self.preview.is_some(), |bar| bar.text_color(rgb(0xfafafa)))
            // With the right sidebar closed, the toolbar draws the background.
            .when(fullscreen, |bar| {
                bar.when(metrics.right > 0.0, |bar| bar.bg(tokens.popover)).on_hover(cx.listener(
                    |this, hovered: &bool, _, cx| {
                        if !*hovered {
                            this.pointer_at_top = false;
                            cx.notify();
                        }
                    },
                ))
            })
            .child(
                button("toggle-right", "panel-right", "Right sidebar", 0.0)
                    .occlude()
                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::RightSidebar, window, cx)))
                    .test_support(),
            )
            .child(
                button("minimize", "minus", "Minimize", BUTTON)
                    .occlude()
                    .window_control_area(WindowControlArea::Min)
                    .test_support(),
            )
            .child(
                button("maximize", maximize_icon, "Maximize", BUTTON * 2.0)
                    .occlude()
                    .window_control_area(WindowControlArea::Max)
                    .test_support(),
            )
            // The close area reaches the very corner, so it is easy to hit when maximized.
            .child(
                div()
                    .id("close")
                    .group("close")
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(px(BUTTON + INSET))
                    .h(px(INSET + HEIGHT))
                    .aria_label("Close")
                    .occlude()
                    .window_control_area(WindowControlArea::Close)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top(px(INSET))
                            .w(px(BUTTON))
                            .h(px(HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(tokens.control_radius)
                            .group_hover("close", |style| style.bg(rgb(0xc42b1c)).text_color(rgb(0xffffff)))
                            .child(icon("x", 15.0)),
                    )
                    .test_support(),
            )
            .into_any_element()
    }
}
