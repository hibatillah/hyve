//! The short message at the bottom, with Undo after an edit.

use gpui_kit::{
    AnyElement, Context, InteractiveElement, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    base::TestSupportExt, div, prelude::FluentBuilder, px,
};
use hyve_core::shortcuts::Command;
use hyve_ui::widgets;
use hyve_ui::{Tokens, motion};

use crate::{Hyve, shell::Metrics};

pub(crate) struct Toast {
    text: SharedString,
    undo: bool,
    serial: u64,
}

impl Hyve {
    pub(crate) fn say(&mut self, text: impl Into<SharedString>, undo: bool, cx: &mut Context<Self>) {
        let serial = self.toast.as_ref().map_or(0, |toast| toast.serial) + 1;
        self.toast = Some(Toast { text: text.into(), undo, serial });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion::TOAST).await;
            let _ = this.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|toast| toast.serial == serial) {
                    this.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// The message on screen, for tests.
    pub fn message(&self) -> Option<&str> {
        self.toast.as_ref().map(|toast| toast.text.as_ref())
    }

    pub(crate) fn render_toast(&mut self, metrics: &Metrics, cx: &mut Context<Self>) -> Option<AnyElement> {
        let toast = self.toast.as_ref()?;
        let tokens = Tokens::get(cx);
        let video = if self.preview.is_some() { 72.0 } else { 0.0 };
        Some(widgets::fade_in(
            "toast-in",
            div()
                .absolute()
                .left(px(metrics.content.x))
                .w(px(metrics.content.width))
                .bottom(px(20.0 + video))
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("toast")
                        .occlude()
                        .max_w(px((metrics.content.width - 32.0).max(200.0)))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .px(px(14.0))
                        .py(px(8.0))
                        .rounded(tokens.panel_radius)
                        .bg(tokens.popover)
                        .border_1()
                        .border_color(tokens.border)
                        .shadow_lg()
                        .aria_label(toast.text.clone())
                        .child(div().min_w_0().truncate().child(toast.text.clone()))
                        .when(toast.undo, |bar| {
                            bar.child(
                                div()
                                    .id("toast-undo")
                                    .flex_none()
                                    .text_color(tokens.accent)
                                    .aria_label("Undo")
                                    .child("Undo")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toast = None;
                                        this.run(Command::Undo, window, cx);
                                    }))
                                    .test_support(),
                            )
                        })
                        .test_support(),
                ),
            self.gallery.animate,
        ))
    }
}
