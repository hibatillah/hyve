//! Small pieces used on many screens.

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Div, ElementId, ImageSource, Img, InteractiveElement, IntoElement,
    ParentElement, Pixels, SharedString, Stateful, StatefulInteractiveElement, Styled, base::TestSupportExt,
    component::Icon, div, img, px,
};

use crate::{Tokens, motion};

/// A Lucide icon by name, such as `folder` or `trash-2`. It takes the surrounding text color.
pub fn icon(name: &str, size: f32) -> Icon {
    Icon::empty().path(SharedString::from(format!("icons/{name}.svg"))).size(px(size)).flex_none()
}

/// An image that keeps exactly this box; `object_fit` decides how the picture sits in it.
///
/// GPUI takes an image's height from its aspect ratio even when a height is set, so the box's ratio is given too.
pub fn picture(image: impl Into<ImageSource>, width: Pixels, height: Pixels) -> Img {
    img(image).w(width).h(height).aspect_ratio(width / height)
}

/// Fades a dialog or message in when it first appears.
pub fn fade_in(id: &'static str, overlay: Div, animate: bool) -> AnyElement {
    if !animate {
        return overlay.into_any_element();
    }
    let animation = Animation::new(motion::MENU).with_easing(motion::ease_out);
    overlay.with_animation(id, animation, |overlay, progress| overlay.opacity(progress)).into_any_element()
}

/// A square button with one icon. `label` is its accessible name, used by tests and the driver.
pub fn icon_button(
    id: impl Into<ElementId>,
    name: &str,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    div()
        .id(id)
        .size(px(28.0))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(tokens.control_radius)
        .text_color(if active { tokens.accent } else { tokens.foreground })
        .hover(|style| style.bg(tokens.hover))
        .aria_label(label.into())
        .child(icon(name, 15.0))
}

/// A row in a sidebar or menu: icon, text, and a count or key on the right.
pub fn row(id: impl Into<ElementId>, selected: bool, cx: &App) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    div()
        .id(id)
        .h(px(28.0))
        .w_full()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .rounded(tokens.control_radius)
        .whitespace_nowrap()
        .overflow_hidden()
        .when_else(selected, |row| row.bg(tokens.selected), |row| row.hover(|style| style.bg(tokens.hover)))
}

/// A removable or clickable pill, for tags, folders, and filters.
pub fn chip(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    let text = text.into();
    div()
        .id(id)
        .h(px(22.0))
        .max_w_full()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .rounded(if tokens.control_radius > px(0.0) { px(11.0) } else { px(0.0) })
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.floating)
        .text_size(px(12.0))
        .aria_label(text.clone())
        .child(div().truncate().child(text))
}

/// Small grey heading above a group.
pub fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px(px(8.0))
        .h(px(24.0))
        .flex()
        .flex_none()
        .items_center()
        .text_size(px(11.0))
        .text_color(Tokens::get(cx).muted)
        .child(text.into())
}

/// A labelled button; `primary` for the one main action of a dialog.
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>, primary: bool, cx: &App) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    let text = text.into();
    div()
        .id(id)
        .h(px(28.0))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .px(px(12.0))
        .rounded(tokens.control_radius)
        .border_1()
        .aria_label(text.clone())
        .when_else(
            primary,
            |button| {
                button
                    .bg(tokens.primary)
                    .border_color(tokens.primary)
                    .text_color(tokens.primary_foreground)
                    .hover(|style| style.opacity(0.9))
            },
            |button| button.bg(tokens.surface).border_color(tokens.border).hover(|style| style.bg(tokens.hover)),
        )
        .child(text)
}

/// Lets tests and the driver find an element by its id and label.
pub fn observed(element: Stateful<Div>) -> AnyElement {
    element.test_support().into_any_element()
}

trait WhenElse: Sized {
    fn when_else(self, condition: bool, then: impl FnOnce(Self) -> Self, other: impl FnOnce(Self) -> Self) -> Self {
        if condition { then(self) } else { other(self) }
    }
}

impl WhenElse for Stateful<Div> {}
