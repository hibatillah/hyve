//! The one slider: size and spacing, video position and volume.

use std::rc::Rc;

use gpui_kit::{
    App, Bounds, DispatchPhase, ElementId, HitboxBehavior, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, RenderOnce, Rgba, SharedString,
    StatefulInteractiveElement, Styled, Window, base::TestSupportExt, canvas, div, px, relative,
};

use crate::Tokens;

type Change = Rc<dyn Fn(f32, &mut Window, &mut App)>;
type Release = Rc<dyn Fn(&mut Window, &mut App)>;

const HEIGHT: f32 = 24.0;
const TRACK: f32 = 4.0;
const KNOB: f32 = 14.0;

/// A horizontal slider over 0 to 1. It fills the width it is given.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    label: SharedString,
    value: f32,
    color: Option<Rgba>,
    marks: Vec<(f32, f32)>,
    change: Change,
    release: Option<Release>,
}

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: f32,
        change: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.clamp(0.0, 1.0),
            color: None,
            marks: Vec::new(),
            change: Rc::new(change),
            release: None,
        }
    }

    pub fn color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    /// Parts of the track drawn stronger, such as what a video has buffered.
    pub fn marks(mut self, marks: Vec<(f32, f32)>) -> Self {
        self.marks = marks;
        self
    }

    /// Called when a drag ends.
    pub fn on_release(mut self, release: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.release = Some(Rc::new(release));
        self
    }
}

/// Where `x` falls along `bounds`, from 0 to 1. The knob's middle never leaves the track.
fn fraction(x: Pixels, bounds: Bounds<Pixels>) -> f32 {
    let travel = (f32::from(bounds.size.width) - KNOB).max(1.0);
    ((f32::from(x - bounds.origin.x) - KNOB / 2.0) / travel).clamp(0.0, 1.0)
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::get(cx);
        let color = self.color.unwrap_or(tokens.accent);
        let dragging = window.use_keyed_state(self.id.clone(), cx, |_, _| false);
        let (change, release) = (self.change, self.release);
        let line = |left: f32, width: f32, fill: Rgba| {
            div()
                .absolute()
                .left(relative(left))
                .top(px((HEIGHT - TRACK) / 2.0))
                .w(relative(width))
                .h(px(TRACK))
                .rounded_full()
                .bg(fill)
        };
        div()
            .id(self.id)
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .aria_label(self.label)
            .child(line(0.0, 1.0, tokens.selected))
            .children(self.marks.iter().map(|(start, end)| line(*start, (end - start).max(0.0), tokens.border_strong)))
            .child(line(0.0, self.value, color))
            .child(
                div().absolute().left_0().right(px(KNOB)).top(px((HEIGHT - KNOB) / 2.0)).h(px(KNOB)).child(
                    div().absolute().left(relative(self.value)).size(px(KNOB)).rounded_full().bg(color).shadow_sm(),
                ),
            )
            .child(
                canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |bounds, hitbox, window, _| {
                        let (down, moved) = (change.clone(), change.clone());
                        let (held, moving, lifted) = (dragging.clone(), dragging.clone(), dragging.clone());
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble
                                && event.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                            {
                                cx.stop_propagation();
                                held.update(cx, |held, _| *held = true);
                                down(fraction(event.position.x, bounds), window, cx);
                            }
                        });
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble && *moving.read(cx) {
                                moved(fraction(event.position.x, bounds), window, cx);
                            }
                        });
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                            if phase == DispatchPhase::Bubble && *lifted.read(cx) {
                                lifted.update(cx, |lifted, _| *lifted = false);
                                if let Some(release) = &release {
                                    release(window, cx);
                                }
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
            .test_support()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{point, size};

    use super::*;

    #[test]
    fn a_press_maps_to_the_track_and_stops_at_its_ends() {
        let bounds = Bounds { origin: point(px(100.0), px(0.0)), size: size(px(214.0), px(24.0)) };
        assert_eq!(fraction(px(0.0), bounds), 0.0);
        assert_eq!(fraction(px(107.0), bounds), 0.0);
        assert_eq!(fraction(px(207.0), bounds), 0.5);
        assert_eq!(fraction(px(900.0), bounds), 1.0);
    }
}
