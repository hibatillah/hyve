//! Grid, Masonry, and List. Only items near the screen are drawn, and every move is animated.

pub(crate) mod drag;
pub(crate) mod import;
mod pointer;
pub mod selection;
pub(crate) mod thumbnails;
mod tiles;

use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    rc::Rc,
    time::Instant,
};

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point, Styled, Window,
    base::TestSupportExt, div, point, px,
};
use hyve_core::{
    Item, ItemId,
    settings::{ItemInfo, ViewMode},
};
use hyve_layout::{Frame, Layout, Mode, Motion, Options, Rect};
use hyve_ui::Tokens;

use crate::{
    Hyve, gallery::drag::FlyBack, gallery::selection::Selection, gallery::thumbnails::Thumbnails, shell::Metrics,
};

const PAD: f32 = 16.0;
const PAD_BOTTOM: f32 = 24.0;

/// An item, or a file still being added.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    Item(ItemId),
    Pending(u64),
}

struct Rubber {
    start: (f32, f32),
    base: Selection,
}

pub(crate) struct Gallery {
    layout: Layout,
    keys: Vec<Key>,
    motion: Motion<Key>,
    laid_out: Option<Options>,
    keys_hash: u64,
    dirty: bool,
    scroll: f32,
    scroll_goal: f32,
    last_tick: Option<Instant>,
    height: f32,
    /// Space above the first row, under the floating bars.
    top: f32,
    /// The falling cards of an empty page, drawn once per theme.
    empty_cards: Option<tiles::EmptyCards>,
    /// Screen position of the gallery's top left corner.
    origin: (f32, f32),
    pub pointer: Point<Pixels>,
    rubber: Option<Rubber>,
    scrollbar_grab: Option<f32>,
    /// A selected item pressed without modifiers; releasing without a drag selects only it.
    narrow_to: Option<ItemId>,
    /// Scroll here after the next layout.
    reveal: Option<ItemId>,
    pub thumbnails: Thumbnails,
    pub dragged: Option<FlyBack>,
    pub drag_taken: bool,
    pub fly_back: Option<FlyBack>,
    pub animate: bool,
}

impl Gallery {
    pub fn new() -> Self {
        Self {
            layout: Layout::new(
                &[],
                Options { mode: Mode::Masonry, width: 0.0, size: 220.0, spacing: 10.0, caption_height: 0.0 },
            ),
            keys: Vec::new(),
            motion: Motion::default(),
            laid_out: None,
            keys_hash: 0,
            dirty: true,
            scroll: 0.0,
            scroll_goal: 0.0,
            last_tick: None,
            height: 0.0,
            top: 0.0,
            empty_cards: None,
            origin: (0.0, 0.0),
            pointer: point(px(0.0), px(0.0)),
            rubber: None,
            scrollbar_grab: None,
            narrow_to: None,
            reveal: None,
            thumbnails: Thumbnails::new(),
            dragged: None,
            drag_taken: false,
            fly_back: None,
            animate: true,
        }
    }

    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    /// A different page starts at the top; items shown on both pages still glide.
    pub fn page_changed(&mut self) {
        self.motion.shift(0.0, -self.scroll);
        self.scroll = 0.0;
        self.scroll_goal = 0.0;
        self.keys_hash = 0;
        self.dirty = true;
    }

    pub fn reveal(&mut self, id: ItemId) {
        self.reveal = Some(id);
    }

    fn maximum_scroll(&self) -> f32 {
        (self.layout.content_height + self.top + PAD_BOTTOM - self.height).max(0.0)
    }

    pub(crate) fn scroll_to(&mut self, value: f32, smooth: bool) {
        self.scroll_goal = value.clamp(0.0, self.maximum_scroll());
        if !smooth || !self.animate {
            self.scroll = self.scroll_goal;
        }
    }

    fn viewport(&self) -> Rect {
        let width = self.laid_out.map_or(0.0, |options| options.width);
        Rect::new(0.0, self.scroll - self.top, width, self.height)
    }

    /// The window position of an item's tile, for the preview to grow from.
    pub fn screen_rect(&self, id: ItemId) -> Option<Rect> {
        let frame = self.motion.frame(Key::Item(id))?;
        let rect = frame.rect;
        Some(Rect::new(
            self.origin.0 + PAD + rect.x,
            self.origin.1 + self.top + rect.y - self.scroll,
            rect.width,
            rect.height - self.laid_out.map_or(0.0, |options| options.caption_height),
        ))
    }

    pub(crate) fn over_item(&self, position: Point<Pixels>) -> bool {
        let (x, y) = self.content_point(position);
        self.layout.hit(x, y).is_some()
    }

    fn content_point(&self, position: Point<Pixels>) -> (f32, f32) {
        (f32::from(position.x) - self.origin.0 - PAD, f32::from(position.y) - self.origin.1 - self.top + self.scroll)
    }
}

fn caption_height(info: ItemInfo, mode: Mode) -> f32 {
    if mode == Mode::List {
        return 0.0;
    }
    let lines = if info.name { 20.0 } else { 0.0 }
        + if info.tags { 18.0 } else { 0.0 }
        + if info.colors { 18.0 } else { 0.0 }
        + if info.rating { 18.0 } else { 0.0 };
    if lines > 0.0 { lines + 6.0 } else { 0.0 }
}

impl Hyve {
    fn layout_mode(&self) -> Mode {
        match self.app.settings().view_mode {
            ViewMode::Grid => Mode::Grid,
            ViewMode::Masonry => Mode::Masonry,
            ViewMode::List => Mode::List,
        }
    }

    /// Recomputes positions when the list or the space changed, keeping the view steady.
    fn relayout(&mut self, width: f32) {
        let settings = self.app.settings();
        let mode = self.layout_mode();
        let options = Options {
            mode,
            width,
            size: settings.size,
            spacing: settings.spacing,
            caption_height: caption_height(settings.item_info, mode),
        };
        if !self.gallery.dirty && self.gallery.laid_out == Some(options) {
            return;
        }
        let mut keys = Vec::with_capacity(self.order.len() + 4);
        keys.extend(self.pending_keys());
        keys.extend(self.order.iter().map(|id| Key::Item(*id)));
        let aspects: Vec<f32> = keys
            .iter()
            .map(|key| match key {
                Key::Item(id) => self.app.item(*id).map_or(1.0, Item::aspect_ratio),
                Key::Pending(_) => 1.0,
            })
            .collect();
        let mut hasher = DefaultHasher::new();
        keys.hash(&mut hasher);
        let keys_hash = hasher.finish();

        let gallery = &mut self.gallery;
        // When only sizes change, the first visible item stays where it is on screen.
        let anchor = (gallery.keys_hash == keys_hash && gallery.scroll > 0.5)
            .then(|| gallery.layout.rects.iter().position(|rect| rect.bottom() > gallery.scroll))
            .flatten()
            .map(|index| (index, gallery.layout.rects[index].y - gallery.scroll));
        gallery.layout = Layout::new(&aspects, options);
        gallery.keys = keys;
        gallery.keys_hash = keys_hash;
        gallery.laid_out = Some(options);
        gallery.dirty = false;
        if let Some((index, offset)) = anchor {
            let wanted = (gallery.layout.rects[index].y - offset).clamp(0.0, gallery.maximum_scroll());
            gallery.motion.shift(0.0, wanted - gallery.scroll);
            gallery.scroll = wanted;
            gallery.scroll_goal = wanted;
        } else {
            let clamped = gallery.scroll_goal.min(gallery.maximum_scroll());
            gallery.motion.shift(0.0, clamped.min(gallery.scroll) - gallery.scroll);
            gallery.scroll = gallery.scroll.min(clamped);
            gallery.scroll_goal = clamped;
        }
        gallery.motion.set_enabled(gallery.animate);
        let viewport = gallery.viewport();
        gallery.motion.retarget(gallery.keys.iter().copied().zip(gallery.layout.rects.iter().copied()), viewport);
        if let Some(id) = gallery.reveal.take() {
            self.reveal_now(id);
        }
    }

    fn reveal_now(&mut self, id: ItemId) {
        let gallery = &mut self.gallery;
        let Some(index) = gallery.keys.iter().position(|key| *key == Key::Item(id)) else { return };
        let rect = gallery.layout.rects[index];
        if rect.y < gallery.scroll {
            gallery.scroll_to(rect.y, true);
        } else if rect.bottom() + gallery.top > gallery.scroll + gallery.height {
            gallery.scroll_to(rect.bottom() + gallery.top + PAD - gallery.height, true);
        }
    }

    /// Advances scrolling and item motion, and asks for another frame while anything moves.
    fn tick(&mut self, window: &mut Window) {
        let gallery = &mut self.gallery;
        let now = Instant::now();
        let seconds = gallery.last_tick.map_or(1.0 / 60.0, |last| now.duration_since(last).as_secs_f32()).min(0.05);
        let difference = gallery.scroll_goal - gallery.scroll;
        let scrolling = difference.abs() > 0.5;
        gallery.scroll =
            if scrolling { gallery.scroll + difference * (1.0 - (-seconds * 22.0).exp()) } else { gallery.scroll_goal };
        let moving = gallery.motion.step(seconds);
        if scrolling || moving {
            gallery.last_tick = Some(now);
            window.request_animation_frame();
        } else {
            gallery.last_tick = None;
        }
    }

    pub(crate) fn render_gallery(
        &mut self,
        metrics: &Metrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let area = metrics.gallery;
        let (old_x, old_y) = self.gallery.origin;
        self.gallery.origin = (area.x, area.y);
        let old_top = std::mem::replace(&mut self.gallery.top, metrics.top);
        // Sidebars and the filter bar appear at once; tiles stay put on screen and glide from there.
        if self.gallery.animate && self.gallery.laid_out.is_some() {
            // A dragged sidebar edge is followed directly.
            let delta_x = if self.resizing.is_none() { old_x - area.x } else { 0.0 };
            self.gallery.motion.shift(delta_x, old_y - area.y + old_top - metrics.top);
        }
        self.gallery.height = area.height;
        self.relayout((area.width - PAD * 2.0).max(1.0));
        self.tick(window);
        self.gallery.thumbnails.next_frame();

        let viewport = self.gallery.viewport();
        let margin = Rect::new(viewport.x, viewport.y - 200.0, viewport.width, viewport.height + 400.0);
        let visible: Vec<(Key, Frame)> = self.gallery.motion.visible(margin).collect();
        let dragged = Rc::new(self.selected());
        let mut tiles = Vec::with_capacity(visible.len());
        for (key, frame) in visible {
            let near = frame.rect.intersects(&viewport);
            tiles.push(match key {
                Key::Item(id) if frame.leaving || !near => self.render_quiet_tile(id, frame, cx),
                Key::Item(id) => self.render_tile(id, frame, &dragged, cx),
                Key::Pending(_) => self.render_pending_tile(frame, cx),
            });
        }
        self.gallery.thumbnails.evict(window, cx);

        let tokens = Tokens::get(cx);
        let rubber = self.gallery.rubber.as_ref().map(|rubber| {
            let area = Rect::from_corners(rubber.start, self.gallery.content_point(self.gallery.pointer));
            div()
                .absolute()
                .left(px(PAD + area.x))
                .top(px(self.gallery.top + area.y - self.gallery.scroll))
                .w(px(area.width))
                .h(px(area.height))
                .border_1()
                .border_color(tokens.accent)
                .bg(tokens.accent_soft)
        });
        let empty = self.gallery.keys.is_empty().then(|| self.render_empty(cx));
        let header = (self.layout_mode() == Mode::List && !self.gallery.keys.is_empty())
            .then(|| self.render_list_header(metrics, cx));
        let scrollbar = self.render_scrollbar(cx);

        div()
            .id("gallery")
            .relative()
            .w(px(area.width))
            .h(px(area.height))
            .overflow_hidden()
            .on_scroll(cx.listener(Self::scroll_wheel))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::background_pressed))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::background_menu))
            .children(tiles)
            .children(rubber)
            .children(header)
            .children(scrollbar)
            .children(empty)
            .test_support()
            .into_any_element()
    }

    /// False while tiles are still gliding.
    pub fn is_settled(&self) -> bool {
        !self.gallery.motion.is_moving()
    }
}
