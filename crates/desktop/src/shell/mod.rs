//! The one view: it owns the state and puts the screen areas together.

pub(crate) mod dialog;
mod extension;
mod glass;
pub(crate) mod menu;
pub(crate) mod sidebar;
pub(crate) mod system;
pub(crate) mod toast;
pub(crate) mod toolbar;
mod window_buttons;
pub(crate) use toolbar::ViewMenu;

use std::time::Instant;

use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_kit::{
    App as Gpui, AppContext, Context, DragMoveEvent, Entity, ExternalPaths, FocusHandle, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use hyve_app::{App, Change};
use hyve_core::Rgb;
use hyve_core::{
    ItemId, View,
    settings::{
        GALLERY_MINIMUM, LEFT_SIDEBAR_MAXIMUM, LEFT_SIDEBAR_MINIMUM, RIGHT_SIDEBAR_MAXIMUM, RIGHT_SIDEBAR_MINIMUM,
        ViewMode,
    },
};
use hyve_layout::Rect;
use hyve_ui::{Tokens, motion};

use crate::{
    benchmark::Benchmark,
    folders::Covers,
    gallery::Gallery,
    gallery::import::Imports,
    gallery::selection::Selection,
    inspector::Inspector,
    preview::{HoverVideo, Preview},
    search::browse::{Browse, Page},
    search::filters::RangeNames,
    settings::SettingsPanel,
    shell::dialog::Dialog,
    shell::menu::Menu,
    shell::sidebar::SidebarState,
    shell::toast::Toast,
};

pub(crate) const GAP: f32 = 6.0;
pub(crate) const TOOLBAR_HEIGHT: f32 = 44.0;
pub(crate) const FILTER_BAR_HEIGHT: f32 = 44.0;
pub(crate) const LIST_HEADER_HEIGHT: f32 = 32.0;
/// Room both floating bars need side by side with the filters inside the right one.
const INLINE_FILTERS_WIDTH: f32 = 940.0;

/// A sidebar on its way in or out: 0 is off screen, 1 is in place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slide {
    from: f32,
    to: f32,
    started: Instant,
}

impl Slide {
    fn resting(shown: bool) -> Self {
        let value = if shown { 1.0 } else { 0.0 };
        Self { from: value, to: value, started: Instant::now() }
    }

    fn value(&self) -> f32 {
        if self.from == self.to {
            return self.to;
        }
        let progress = self.started.elapsed().as_secs_f32() / motion::PANEL.as_secs_f32();
        self.from + (self.to - self.from) * motion::ease_out(progress)
    }

    fn aim(&mut self, shown: bool, animate: bool) {
        let to = if shown { 1.0 } else { 0.0 };
        if self.to != to {
            *self = Self { from: if animate { self.value() } else { to }, to, started: Instant::now() };
        }
    }

    fn moving(&self) -> bool {
        self.from != self.to && self.started.elapsed() < motion::PANEL
    }
}

/// Which sidebar edge is being dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

/// Where everything sits this frame, worked out from the window size so nothing lags a frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Metrics {
    pub window: (f32, f32),
    /// Sidebar widths; zero when hidden.
    pub left: f32,
    pub right: f32,
    /// How far each sidebar is still outside the window while it slides.
    pub left_offset: f32,
    pub right_offset: f32,
    /// The solid middle column.
    pub content: Rect,
    /// The gallery inside it.
    pub gallery: Rect,
    /// Space above the first row of items, under the floating bars.
    pub top: f32,
    pub filters_inline: bool,
    pub filter_row: bool,
}

pub struct Hyve {
    pub(crate) app: App,
    pub(crate) focus: FocusHandle,
    pub(crate) browse: Browse,
    pub(crate) selection: Selection,
    /// The items on screen, in order. Refreshed by `changed`.
    pub(crate) order: Vec<ItemId>,
    pub(crate) gallery: Gallery,
    pub(crate) left_width: f32,
    pub(crate) right_width: f32,
    pub(crate) resizing: Option<Side>,
    left_slide: Slide,
    right_slide: Slide,
    pub(crate) menu: Option<Menu>,
    pub(crate) dialog: Option<Dialog>,
    pub(crate) settings_panel: Option<SettingsPanel>,
    pub(crate) preview: Option<Preview>,
    pub(crate) toast: Option<Toast>,
    pub(crate) inspector: Inspector,
    pub(crate) search: Entity<gpui_kit::component::input::InputState>,
    pub(crate) filter_bar: bool,
    /// The scale asked of the window and not yet seen.
    pub(crate) scale_requested: Option<f32>,
    pub(crate) transfer: Option<crate::settings::Transfer>,
    pub(crate) range_names: RangeNames,
    pub(crate) color_picker: Entity<ColorPickerState>,
    /// The color filter the picker set, so a new pick replaces it.
    pub(crate) picked_color: Option<Rgb>,
    pub(crate) api: extension::Api,
    pub(crate) view_menu: Option<ViewMenu>,
    pub(crate) sidebar: SidebarState,
    pub(crate) covers: Covers,
    pub(crate) hover: HoverVideo,
    pub(crate) benchmark: Option<Benchmark>,
    pub(crate) pointer_at_top: bool,
    pub(crate) maximized: bool,
    pub(crate) imports: Imports,
    pub(crate) _subscriptions: Vec<Subscription>,
    pub(crate) glass: glass::Glass,
}

impl Hyve {
    pub fn new(app: App, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = app.settings().clone();
        let view = settings.last_view;
        // A folder or tag that was deleted since must not open as an empty page.
        let view = match view {
            View::Folder(id) if app.library().folder(id).is_none() => View::All,
            View::Tag(id) if app.library().tag(id).is_none() => View::All,
            view => view,
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let search = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx).placeholder("Search"));
        let inspector = Inspector::new(window, cx);
        let mut _subscriptions = vec![cx.subscribe_in(&search, window, Self::search_event)];
        _subscriptions.extend(inspector.subscribe(window, cx));
        let color_picker = cx.new(|cx| ColorPickerState::new(window, cx));
        _subscriptions.push(cx.subscribe(&color_picker, |this, _, event: &ColorPickerEvent, cx| {
            let ColorPickerEvent::Change(color) = event;
            if let Some(color) = color {
                this.pick_color(*color, cx);
            }
        }));
        _subscriptions.push(cx.observe_window_appearance(window, |this, window, cx| this.refresh_theme(window, cx)));
        _subscriptions.push(cx.observe_window_bounds(window, |this, _, cx| {
            // A popup window does not follow when the main one moves or resizes.
            if this.glass.allowed {
                this.dismiss_popups(cx);
            }
            cx.notify();
        }));
        _subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if this.glass.allowed && !window.is_window_active() {
                this.dismiss_popups(cx);
            }
        }));
        let mut hyve = Self {
            left_width: settings.left_sidebar_width,
            right_width: settings.right_sidebar_width,
            app,
            focus,
            browse: Browse::new(view),
            selection: Selection::default(),
            order: Vec::new(),
            gallery: Gallery::new(),
            resizing: None,
            left_slide: Slide::resting(settings.left_sidebar_visible),
            right_slide: Slide::resting(settings.right_sidebar_visible),
            menu: None,
            dialog: None,
            settings_panel: None,
            preview: None,
            toast: None,
            inspector,
            search,
            filter_bar: false,
            scale_requested: None,
            transfer: None,
            range_names: RangeNames::default(),
            color_picker,
            picked_color: None,
            api: Default::default(),
            view_menu: None,
            sidebar: SidebarState::default(),
            covers: Covers::default(),
            hover: HoverVideo::default(),
            benchmark: None,
            pointer_at_top: false,
            maximized: false,
            imports: Imports::default(),
            _subscriptions,
            glass: glass::Glass::default(),
        };
        hyve.refresh_theme(window, cx);
        hyve.changed(cx);
        hyve.watch_sync(cx);
        hyve
    }

    pub fn app(&self) -> &App {
        &self.app
    }

    /// The items on screen, in order.
    /// Where an item's tile is drawn in the window right now.
    pub fn color_picker(&self) -> &Entity<ColorPickerState> {
        &self.color_picker
    }

    pub fn item_screen_rect(&self, id: ItemId) -> Option<hyve_layout::Rect> {
        self.gallery.screen_rect(id)
    }

    pub fn order(&self) -> &[ItemId] {
        &self.order
    }

    pub fn selected(&self) -> Vec<ItemId> {
        self.selection.in_order(&self.order)
    }

    /// Call after anything that changes what is listed.
    pub(crate) fn changed(&mut self, cx: &mut Context<Self>) {
        self.order = self.browse.visible(&self.app);
        self.selection.keep(&self.order);
        self.gallery.invalidate();
        self.refresh_stats();
        self.inspector.invalidate();
        cx.notify();
    }

    pub fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.browse.go(page) {
            self.arrived(cx);
        }
    }

    /// After the page changed, by a click or by Back.
    pub(crate) fn arrived(&mut self, cx: &mut Context<Self>) {
        self.selection.clear();
        self.preview = None;
        self.gallery.page_changed();
        if let Some(view) = self.browse.view() {
            self.save(cx, |settings| settings.last_view = view);
        }
        self.changed(cx);
    }

    pub(crate) fn save(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut hyve_core::Settings)) {
        if let Err(error) = self.app.update_settings(change) {
            self.failed(&error, cx);
        }
    }

    pub(crate) fn failed(&mut self, error: &anyhow::Error, cx: &mut Context<Self>) {
        log::error!(target: "hyve", "{error:#}");
        self.say(format!("{error:#}"), false, cx);
    }

    /// Records a finished edit for undo and tells the user.
    pub(crate) fn apply(&mut self, result: anyhow::Result<Change>, cx: &mut Context<Self>) {
        match result {
            Ok(change) if !change.is_empty() => {
                let label = change.label.clone();
                self.app.commit(change);
                self.say(label, true, cx);
            }
            Ok(_) => {}
            Err(error) => self.failed(&error, cx),
        }
        self.changed(cx);
    }

    pub(crate) fn metrics(&self, window: &Window) -> Metrics {
        let size = window.viewport_size();
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let (left_shown, right_shown) = (self.left_slide.value(), self.right_slide.value());
        let left = if left_shown > 0.0 { self.left_width } else { 0.0 };
        let mut right = if right_shown > 0.0 { self.right_width } else { 0.0 };
        let full = |sidebar: f32| if sidebar > 0.0 { sidebar + GAP * 2.0 } else { 0.0 };
        // The right sidebar gives way before the gallery gets too narrow to use.
        if width - full(left) - full(right) < GALLERY_MINIMUM {
            right = 0.0;
        }
        let (left_column, right_column) = (full(left) * left_shown, full(right) * right_shown);
        let (left_offset, right_offset) = (full(left) - left_column, full(right) - right_column);
        let content = Rect::new(left_column, 0.0, (width - left_column - right_column).max(0.0), height);
        let reserve = if right == 0.0 { window_buttons::WIDTH } else { 0.0 };
        let filters_inline = self.filter_bar && content.width - reserve >= INLINE_FILTERS_WIDTH;
        let filter_row = self.filter_bar && (!filters_inline || self.browse.is_narrowed());
        let list = self.app.settings().view_mode == ViewMode::List && matches!(self.browse.page, Page::Items(_));
        let mut top = GAP + TOOLBAR_HEIGHT + GAP;
        if filter_row {
            top += FILTER_BAR_HEIGHT + GAP;
        }
        if list {
            top += LIST_HEADER_HEIGHT + 2.0;
        }
        let gallery = content;
        Metrics {
            window: (width, height),
            left,
            right,
            left_offset,
            right_offset,
            content,
            gallery,
            top,
            filters_inline,
            filter_row,
        }
    }

    fn drag_sidebar(&mut self, x: f32, window: &Window, cx: &mut Context<Self>) {
        let width = f32::from(window.viewport_size().width);
        match self.resizing {
            Some(Side::Left) => {
                self.left_width = (x - GAP).clamp(LEFT_SIDEBAR_MINIMUM, LEFT_SIDEBAR_MAXIMUM);
            }
            Some(Side::Right) => {
                self.right_width = (width - x - GAP).clamp(RIGHT_SIDEBAR_MINIMUM, RIGHT_SIDEBAR_MAXIMUM);
            }
            None => return,
        }
        cx.notify();
    }

    fn finish_resize(&mut self, cx: &mut Context<Self>) {
        if self.resizing.take().is_some() {
            let (left, right) = (self.left_width, self.right_width);
            self.save(cx, |settings| {
                settings.left_sidebar_width = left;
                settings.right_sidebar_width = right;
            });
            cx.notify();
        }
    }

    fn resize_handle(&self, side: Side, x: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let id = match side {
            Side::Left => "resize-left",
            Side::Right => "resize-right",
        };
        div()
            .id(id)
            .absolute()
            .top(px(48.0))
            .bottom(px(16.0))
            .left(px(x - 4.0))
            .w(px(8.0))
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    this.resizing = Some(side);
                    cx.stop_propagation();
                }),
            )
            .test_support()
    }
}

impl Render for Hyve {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_glass(window, cx);
        self.keep_interface_size(window);
        // Keys go to the focused element, so something must always hold focus.
        if window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        let tokens = Tokens::get(cx);
        let settings = self.app.settings();
        self.left_slide.aim(settings.left_sidebar_visible, self.gallery.animate);
        self.right_slide.aim(settings.right_sidebar_visible, self.gallery.animate);
        if self.left_slide.moving() || self.right_slide.moving() {
            window.request_animation_frame();
        }
        let metrics = self.metrics(window);
        let fullscreen = window.is_fullscreen();
        self.benchmark_frame(window, cx);
        self.advance_hover_video(window);
        self.maximized = window.is_maximized();
        let content = metrics.content;
        let left_column = content.x;
        let right_column = metrics.window.0 - content.right();

        div()
            .id("hyve")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(hyve_ui::size::FONT)
            .text_size(px(hyve_ui::size::TEXT))
            .line_height(px(18.0))
            .text_color(tokens.foreground)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, window, cx| {
                this.drag_sidebar(f32::from(event.position.x), window, cx);
                this.pointer_moved(event, window, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.finish_resize(cx);
                    this.pointer_released(window, cx);
                }),
            )
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<crate::gallery::drag::DraggedItems>, _, _| {
                this.gallery.pointer = event.event.position;
            }))
            .capture_any_mouse_up(cx.listener(|this, _, window, cx| this.drag_ending(window, cx)))
            .when(left_column > 0.0, |root| {
                root.child(div().absolute().left_0().top_0().bottom_0().w(px(left_column)).bg(tokens.gutter))
            })
            .when(right_column > 0.5, |root| {
                root.child(div().absolute().right_0().top_0().bottom_0().w(px(right_column)).bg(tokens.gutter))
            })
            .child(
                div()
                    .id("content")
                    .absolute()
                    .left(px(content.x))
                    .top_0()
                    .w(px(content.width))
                    .h(px(content.height))
                    .bg(tokens.content)
                    .child(self.render_drop_catcher(cx))
                    .child(match self.browse.page {
                        Page::Items(_) => self.render_gallery(&metrics, window, cx),
                        Page::Folders => self.render_folder_page(&metrics, window, cx),
                        Page::Tags => self.render_tag_page(&metrics, cx),
                    })
                    // The bars float over the gallery, which scrolls under them.
                    .child(self.render_toolbar(&metrics, window, cx))
                    .when(metrics.filter_row, |column| column.child(self.render_filter_bar(&metrics, cx)))
                    .child(self.render_drop_overlay(cx)),
            )
            .when(metrics.left > 0.0, |root| {
                root.child(self.render_sidebar(&metrics, cx)).child(self.resize_handle(
                    Side::Left,
                    GAP + metrics.left - metrics.left_offset,
                    cx,
                ))
            })
            .when(metrics.right > 0.0, |root| {
                root.child(self.render_inspector(&metrics, window, cx)).child(self.resize_handle(
                    Side::Right,
                    metrics.window.0 - GAP - metrics.right + metrics.right_offset,
                    cx,
                ))
            })
            .children(self.render_preview(&metrics, window, cx))
            .children(self.render_settings(&metrics, cx))
            .children(self.render_dialog(window, cx))
            .children(self.render_toast(&metrics, cx))
            // A press in this window closes the popup window, which cannot see it.
            .when(self.glass_on(cx), |root| {
                root.capture_any_mouse_down(cx.listener(|this, _, _, cx| this.dismiss_popups(cx)))
            })
            .children(self.render_view_menu(window, cx))
            .children(self.render_menu(window, cx))
            .children(self.render_fly_back(window, cx))
            .child(self.render_window_buttons(&metrics, fullscreen, cx))
            // Files dropped outside a sidebar row or the content area are ignored on purpose.
            .on_drop::<ExternalPaths>(|_, _, cx: &mut Gpui| cx.stop_propagation())
    }
}
