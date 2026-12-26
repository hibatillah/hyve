//! Small pieces used on many screens.

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Div, ElementId, ImageSource, Img, InteractiveElement, IntoElement,
    ParentElement, Pixels, SharedString, Stateful, StatefulInteractiveElement, Styled, base::TestSupportExt,
    component::Icon, div, img, px,
};

use crate::{Tokens, motion, size as sizes};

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
        .size(px(sizes::CONTROL))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(tokens.control_radius)
        .text_color(if active { tokens.accent } else { tokens.foreground })
        .hover(|style| style.bg(tokens.hover))
        .aria_label(label.into())
        .child(icon(name, sizes::ICON))
}

/// A row in a sidebar or menu: icon, text, and a count or key on the right.
pub fn row(id: impl Into<ElementId>, selected: bool, cx: &App) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    div()
        .id(id)
        .h(px(sizes::CONTROL))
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
        .h(px(sizes::CHIP))
        .max_w_full()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.0))
        .px(px(8.0))
        .rounded(tokens.chip_radius)
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.floating)
        .text_size(px(sizes::TEXT_SMALL))
        .aria_label(text.clone())
        .child(div().truncate().child(text))
}

/// Small grey heading above a group.
pub fn heading(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px(px(8.0))
        .h(px(sizes::CHIP))
        .flex()
        .flex_none()
        .items_center()
        .text_size(px(sizes::TEXT_SMALL))
        .text_color(Tokens::get(cx).muted)
        .child(text.into())
}

/// A labelled button; `primary` for the one main action of a dialog.
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>, primary: bool, cx: &App) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    let text = text.into();
    div()
        .id(id)
        .h(px(sizes::CONTROL))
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

/// The frame of a segmented control; fill it with `segment`s.
pub fn segmented(cx: &App) -> Div {
    let tokens = Tokens::get(cx);
    div().flex().gap(px(2.0)).p(px(2.0)).rounded(tokens.control_radius).bg(tokens.hover)
}

/// One choice in a segmented control, or one toggle beside others.
pub fn segment(id: impl Into<ElementId>, text: impl Into<SharedString>, active: bool, cx: &App) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    let text = text.into();
    div()
        .id(id)
        .h(px(sizes::CONTROL - 4.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(tokens.chip_radius)
        .when_else(
            active,
            |segment| segment.bg(tokens.selected),
            |segment| segment.text_color(tokens.muted).hover(|style| style.bg(tokens.hover)),
        )
        .aria_label(text.clone())
        .child(text)
}

/// An on/off switch; the caller adds the click.
pub fn switch(id: impl Into<ElementId>, label: impl Into<SharedString>, on: bool, cx: &App) -> Stateful<Div> {
    let tokens = Tokens::get(cx);
    div()
        .id(id)
        .w(px(36.0))
        .h(px(20.0))
        .flex()
        .flex_none()
        .items_center()
        .px(px(2.0))
        .rounded_full()
        .bg(if on { tokens.accent } else { tokens.border_strong })
        .when_else(on, |track| track.justify_end(), |track| track)
        .aria_label(label.into())
        .child(div().size(px(16.0)).rounded_full().bg(gpui_kit::white()))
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
