//! Dragging items: the small stack at the cursor, drop targets, and the flight back after a cancel.

use std::{rc::Rc, sync::Arc, time::Instant};

use gpui_kit::{
    Animation, AnimationExt, AnyElement, AppContext, Context, IntoElement, ObjectFit, ParentElement, Pixels, Point,
    Render, RenderImage, Styled, StyledImage, Window, div, point, px,
};
use hyve_core::{FolderId, ItemId, TagId, View};
use hyve_ui::{Tokens, motion, widgets};

use crate::Hyve;

const SIDE: f32 = 72.0;

/// What is being dragged. Shared so a large selection is not copied every frame.
#[derive(Clone)]
pub(crate) struct DraggedItems(pub Rc<Vec<ItemId>>);

/// Somewhere items can be dropped.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Target {
    Folder(FolderId),
    Tag(TagId),
    Trash,
}

/// The thumbnail stack that follows the cursor.
pub(crate) struct DragStack {
    /// The pressed item first.
    images: Vec<Arc<RenderImage>>,
    count: usize,
    /// Where on the tile the drag began; the stack sits under the cursor, not the tile corner.
    grab: Point<Pixels>,
}

impl DragStack {
    pub fn new(images: Vec<Arc<RenderImage>>, count: usize, grab: Point<Pixels>) -> Self {
        Self { images, count, grab }
    }
}

fn stack(images: &[Arc<RenderImage>], count: usize, side: f32, tokens: &Tokens) -> gpui_kit::Div {
    let mut stack = div().relative().w(px(side)).h(px(side));
    let shown = count.min(3);
    for layer in (0..shown).rev() {
        let offset = layer as f32 * 5.0;
        let card = div()
            .absolute()
            .left(px(offset))
            .top(px(offset))
            .size_full()
            .rounded(tokens.tile_radius)
            .bg(tokens.surface)
            .border_1()
            .border_color(tokens.border_strong)
            .shadow_lg()
            .overflow_hidden();
        stack = stack.child(match images.get(layer) {
            Some(image) => card.child(
                widgets::picture(image.clone(), px(side), px(side))
                    .object_fit(ObjectFit::Cover)
                    .rounded(tokens.tile_radius),
            ),
            None => card,
        });
    }
    if count > 1 {
        stack = stack.child(
            div()
                .absolute()
                .top(px(-8.0))
                .right(px(-8.0))
                .min_w(px(22.0))
                .h(px(22.0))
                .px(px(6.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(tokens.accent)
                .text_color(hyve_ui::theme::on_accent(tokens.accent))
                .text_size(px(hyve_ui::size::TEXT_SMALL))
                .child(count.to_string()),
        );
    }
    stack
}

impl Render for DragStack {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tokens = Tokens::get(cx);
        let images = self.images.clone();
        let count = self.count;
        div().pl(self.grab.x - px(SIDE / 2.0)).pt(self.grab.y - px(SIDE / 2.0)).child(div().with_animation(
            "drag-shrink",
            Animation::new(motion::DRAG).with_easing(motion::ease_out),
            move |holder, progress| {
                let side = SIDE * (1.6 - 0.6 * progress);
                holder
                    .ml(px((SIDE - side) / 2.0))
                    .mt(px((SIDE - side) / 2.0))
                    .child(stack(&images, count, side, &tokens))
            },
        ))
    }
}

/// The stack returning to where it was picked up.
pub(crate) struct FlyBack {
    pub images: Vec<Arc<RenderImage>>,
    pub count: usize,
    pub from: Point<Pixels>,
    pub to: Point<Pixels>,
    pub started: Instant,
}

impl Hyve {
    /// Remembers what a new drag looks like, in case it is cancelled.
    pub(crate) fn drag_started(&mut self, images: Vec<Arc<RenderImage>>, count: usize, origin: Point<Pixels>) {
        self.gallery.drag_taken = false;
        self.gallery.dragged = Some(FlyBack { images, count, from: origin, to: origin, started: Instant::now() });
    }

    /// Runs as the button is released, before drop targets act.
    pub(crate) fn drag_ending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !cx.has_active_drag() || self.gallery.dragged.is_none() {
            return;
        }
        let pointer = window.mouse_position();
        cx.defer_in(window, move |this, _, cx| {
            if let Some(mut flight) = this.gallery.dragged.take()
                && !this.gallery.drag_taken
            {
                flight.from = pointer;
                flight.started = Instant::now();
                this.gallery.fly_back = Some(flight);
                cx.notify();
            }
        });
    }

    /// Escape during a drag.
    pub(crate) fn cancel_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !cx.has_active_drag() {
            return false;
        }
        let pointer = window.mouse_position();
        cx.stop_active_drag(window);
        if let Some(mut flight) = self.gallery.dragged.take() {
            flight.from = pointer;
            flight.started = Instant::now();
            self.gallery.fly_back = Some(flight);
        }
        cx.notify();
        true
    }

    pub(crate) fn render_fly_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let flight = self.gallery.fly_back.as_ref()?;
        let progress = flight.started.elapsed().as_secs_f32() / motion::DRAG.as_secs_f32();
        if progress >= 1.0 {
            self.gallery.fly_back = None;
            cx.notify();
            return None;
        }
        window.request_animation_frame();
        let eased = motion::ease_out(progress);
        let at = point(
            flight.from.x + (flight.to.x - flight.from.x) * eased,
            flight.from.y + (flight.to.y - flight.from.y) * eased,
        );
        Some(
            div()
                .absolute()
                .left(at.x - px(SIDE / 2.0))
                .top(at.y - px(SIDE / 2.0))
                .opacity(1.0 - progress * 0.5)
                .child(stack(&flight.images, flight.count, SIDE, &Tokens::get(cx)))
                .into_any_element(),
        )
    }

    /// Items released on a folder, tag, or Trash. Alt moves out of the folder being viewed.
    pub(crate) fn drop_items(&mut self, ids: &[ItemId], target: Target, window: &mut Window, cx: &mut Context<Self>) {
        self.gallery.drag_taken = true;
        let result = match target {
            Target::Folder(folder) => match self.browse.view() {
                Some(View::Folder(from)) if window.modifiers().alt && from != folder => {
                    self.app.move_to_folder(ids, from, folder)
                }
                _ => self.app.add_to_folder(ids, folder),
            },
            Target::Tag(tag) => match self.app.library().tag(tag).map(|tag| tag.name.clone()) {
                Some(name) => self.app.add_tag(ids, &name),
                None => return,
            },
            Target::Trash => self.app.trash(ids),
        };
        self.apply(result, cx);
    }

    pub(crate) fn drag_stack_for(
        stack_images: Vec<Arc<RenderImage>>,
        count: usize,
        grab: Point<Pixels>,
        cx: &mut gpui_kit::App,
    ) -> gpui_kit::Entity<DragStack> {
        cx.new(|_| DragStack::new(stack_images, count, grab))
    }
}
