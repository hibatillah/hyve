//! Clicks, rubber band, wheel, and arrow keys in the gallery.

use crate::Hyve;
use gpui_kit::{ClickEvent, Context, MouseButton, MouseDownEvent, MouseMoveEvent, ScrollEvent, Window, px};
use hyve_core::ItemId;
use hyve_layout::{Direction, Rect};

use super::*;

impl Hyve {
    pub(super) fn press(&mut self, id: ItemId, event: &MouseDownEvent, cx: &mut Context<Self>) {
        self.gallery.narrow_to = None;
        self.gallery.pointer = event.position;
        let modifiers = event.modifiers;
        if modifiers.shift {
            self.selection.range(id, &self.order);
        } else if modifiers.control || modifiers.platform {
            self.selection.toggle(id);
        } else if !self.selection.contains(id) {
            self.selection.only(id);
        } else {
            self.gallery.narrow_to = Some(id);
        }
        self.inspector.invalidate();
        cx.notify();
    }

    pub(super) fn clicked(&mut self, id: ItemId, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.gallery.narrow_to.take() == Some(id) {
            self.selection.only(id);
            self.inspector.invalidate();
            cx.notify();
        }
        let modifiers = event.modifiers();
        if event.click_count() == 2 && !modifiers.control && !modifiers.shift {
            self.selection.only(id);
            self.open_item(id, window, cx);
        }
    }

    pub(super) fn background_pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_field(window, cx);
        let (x, y) = self.gallery.content_point(event.position);
        if self.gallery.layout.hit(x, y).is_some() {
            return;
        }
        self.gallery.pointer = event.position;
        let keep = event.modifiers.control || event.modifiers.shift;
        if !keep {
            self.selection.clear();
        }
        self.gallery.rubber = Some(Rubber { start: (x, y), base: self.selection.clone() });
        self.inspector.invalidate();
        cx.notify();
    }

    /// Selection box and scrollbar follow the pointer, even outside the gallery.
    pub(crate) fn pointer_moved(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.gallery.pointer = event.position;
        if event.pressed_button != Some(MouseButton::Left) {
            self.gallery.rubber = None;
            self.gallery.scrollbar_grab = None;
            return;
        }
        let y = f32::from(event.position.y) - self.gallery.origin.1;
        if let Some(grab) = self.gallery.scrollbar_grab {
            let maximum = self.gallery.maximum_scroll();
            let height = self.gallery.height;
            let thumb = (height * height / (height + maximum)).max(32.0);
            self.gallery.scroll_to((y - grab) / (height - thumb).max(1.0) * maximum, false);
            cx.notify();
        }
        if self.gallery.rubber.is_none() {
            return;
        }
        // Near an edge the list scrolls so the box can reach further.
        let push = if y < 24.0 { y - 24.0 } else { (y - self.gallery.height + 24.0).max(0.0) };
        if push != 0.0 {
            self.gallery.scroll_to(self.gallery.scroll + push, false);
        }
        let pointer = self.gallery.content_point(event.position);
        let Some(rubber) = &self.gallery.rubber else { return };
        let area = Rect::from_corners(rubber.start, pointer);
        let covered: Vec<ItemId> = self
            .gallery
            .layout
            .intersecting(area)
            .into_iter()
            .filter_map(|index| match self.gallery.keys[index] {
                Key::Item(id) => Some(id),
                Key::Pending(_) => None,
            })
            .collect();
        self.selection.boxed(&rubber.base, covered);
        self.inspector.invalidate();
        cx.notify();
    }

    pub(crate) fn pointer_released(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let had = self.gallery.rubber.take().is_some() | self.gallery.scrollbar_grab.take().is_some();
        if had {
            cx.notify();
        }
    }

    pub(super) fn scroll_wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.modifiers.control {
            // Ctrl+wheel changes item size, as in Explorer.
            let delta = f32::from(event.delta.pixel_delta(px(40.0)).y);
            if delta != 0.0 {
                use hyve_core::shortcuts::Command;
                self.run(if delta > 0.0 { Command::Larger } else { Command::Smaller }, window, cx);
            }
            return;
        }
        let delta = event.delta.pixel_delta(px(40.0));
        let wheel = matches!(event.delta, gpui_kit::ScrollDelta::Lines(_));
        self.gallery.scroll_to(self.gallery.scroll_goal - f32::from(delta.y), wheel);
        self.hover_video_stop();
        cx.notify();
    }

    /// Arrow keys, Home, and End.
    pub(crate) fn move_selection(
        &mut self,
        direction: Option<Direction>,
        to_end: bool,
        extend: bool,
        cx: &mut Context<Self>,
    ) {
        let first_item = self.gallery.keys.iter().position(|key| matches!(key, Key::Item(_)));
        let Some(first_item) = first_item else { return };
        let current =
            self.selection.cursor().and_then(|id| self.gallery.keys.iter().position(|key| *key == Key::Item(id)));
        let target = match (direction, current) {
            (Some(direction), Some(current)) => self.gallery.layout.neighbor(current, direction),
            (Some(_), None) => Some(first_item),
            (None, _) if to_end => Some(self.gallery.keys.len() - 1),
            (None, _) => Some(first_item),
        };
        let Some(Key::Item(id)) = target.map(|index| self.gallery.keys[index]) else { return };
        if extend {
            self.selection.range(id, &self.order);
        } else {
            self.selection.only(id);
        }
        self.reveal_now(id);
        self.inspector.invalidate();
        cx.notify();
    }
}
