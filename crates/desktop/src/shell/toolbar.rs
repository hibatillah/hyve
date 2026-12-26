//! The row above the gallery, and the View popover with its sliders.

use gpui_kit::{
    AnyElement, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Point, StatefulInteractiveElement, Styled, Subscription, Window, WindowControlArea, anchored,
    base::TestSupportExt,
    component::{
        input::Input,
        slider::{Slider, SliderEvent, SliderState},
    },
    deferred, div,
    prelude::FluentBuilder,
    px,
};
use hyve_core::{
    SortKey, View,
    settings::{ImageFit, SIZE_MAXIMUM, SIZE_MINIMUM, SPACING_MAXIMUM, ViewMode},
    shortcuts::{Command, display},
};
use hyve_ui::{Tokens, icon, widgets};

use crate::{
    Hyve,
    gallery::drag::DraggedItems,
    search::browse::Page,
    shell::menu::{Choice, Entry},
    shell::window_buttons,
    shell::{Metrics, TOOLBAR_HEIGHT},
};

pub(crate) struct ViewMenu {
    pub(super) position: Point<Pixels>,
    size: Entity<SliderState>,
    spacing: Entity<SliderState>,
    _subscriptions: [Subscription; 2],
}

impl Hyve {
    fn title(&self) -> String {
        let library = self.app.library();
        match self.browse.page {
            Page::Folders => "Folders".into(),
            Page::Items(View::Inbox) => "Inbox".into(),
            Page::Items(View::All) => "All".into(),
            Page::Items(View::Trash) => "Trash".into(),
            Page::Items(View::Folder(id)) => library.folder_path(id),
            Page::Items(View::Tag(id)) => library.tag(id).map(|tag| format!("#{}", tag.name)).unwrap_or_default(),
        }
    }

    fn tooltip_label(&self, label: &str, command: Command) -> String {
        match command.key(&self.app.settings().shortcuts) {
            Some(key) => format!("{label} ({})", display(key)),
            None => label.into(),
        }
    }

    fn tool(
        &self,
        id: &'static str,
        name: &'static str,
        label: &str,
        command: Command,
        active: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text: gpui_kit::SharedString = self.tooltip_label(label, command).into();
        widgets::icon_button(id, name, label.to_string(), active, cx)
            .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx))
            .on_click(cx.listener(move |this, _, window, cx| this.run(command, window, cx)))
            .test_support()
            .into_any_element()
    }

    pub(crate) fn render_toolbar(&mut self, metrics: &Metrics, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let count = match self.browse.page {
            Page::Items(_) => Some(self.order.len()),
            Page::Folders => None,
        };
        let selected = self.selection.len();
        let settings = self.app.settings();
        let left_hidden = !settings.left_sidebar_visible || metrics.left == 0.0;
        let right_hidden = metrics.right == 0.0;
        let can_add = self.browse.destination().is_ok();
        // Narrow windows lose the search box last.
        let search_width = (metrics.content.width - 420.0).clamp(120.0, 260.0);

        div()
            .id("toolbar")
            .w(px(metrics.content.width))
            .h(px(TOOLBAR_HEIGHT))
            .flex()
            .items_center()
            .gap(px(4.0))
            .pl(px(12.0))
            .pr(px(if right_hidden { window_buttons::WIDTH + 12.0 } else { 12.0 }))
            .when(left_hidden, |bar| {
                bar.child(self.tool("show-left", "panel-left", "Show left sidebar", Command::LeftSidebar, false, cx))
                    .child(self.tool("open-settings", "settings", "Settings", Command::OpenSettings, false, cx))
            })
            .child(
                widgets::icon_button("back", "chevron-left", "Back", false, cx)
                    .when(!self.browse.can_go_back(), |button| button.opacity(0.35))
                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::Back, window, cx)))
                    .test_support(),
            )
            .child(
                widgets::icon_button("forward", "chevron-right", "Forward", false, cx)
                    .when(!self.browse.can_go_forward(), |button| button.opacity(0.35))
                    .on_click(cx.listener(|this, _, window, cx| this.run(Command::Forward, window, cx)))
                    .test_support(),
            )
            .child(div().flex_none().max_w(px(220.0)).truncate().text_size(px(14.0)).child(self.title()))
            .when_some(count, |bar, count| {
                bar.child(div().flex_none().ml(px(6.0)).text_color(tokens.muted).text_size(px(12.0)).child(
                    if selected > 1 {
                        format!("{selected} of {count} selected")
                    } else if count == 1 {
                        "1 item".into()
                    } else {
                        format!("{count} items")
                    },
                ))
            })
            // Empty space moves the window.
            .child(div().flex_1().h_full().min_w(px(16.0)).window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .id("search-box")
                    .w(px(search_width))
                    .h(px(30.0))
                    .flex_none()
                    .drag_over::<gpui_kit::ExternalPaths>(move |style, _, _, _| {
                        style.border_2().border_color(tokens.accent)
                    })
                    .drag_over::<DraggedItems>(move |style, _, _, _| style.border_2().border_color(tokens.accent))
                    .rounded(tokens.control_radius)
                    .on_drop(cx.listener(|this, paths: &gpui_kit::ExternalPaths, _, cx| {
                        cx.stop_propagation();
                        if let Some(path) = paths.paths().first() {
                            this.search_by_picture(path.clone(), cx);
                        }
                    }))
                    .on_drop(cx.listener(|this, items: &DraggedItems, _, cx| {
                        this.gallery.drag_taken = true;
                        if let Some(id) = items.0.first() {
                            this.search_like_item(*id, cx);
                        }
                    }))
                    .child(
                        Input::new(&self.search).prefix(icon("search", 14.0).text_color(tokens.muted)).cleanable(true),
                    )
                    .test_support(),
            )
            .child(self.tool("filter-button", "list-filter", "Filters", Command::OpenFilters, self.filter_bar, cx))
            .child(self.tool("view-button", "layout-grid", "View", Command::ViewMenu, self.view_menu.is_some(), cx))
            .child(
                widgets::icon_button("sort-button", "arrow-up-down", "Sort", false, cx)
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        this.open_checklist(event.position(), Self::sort_entries, cx)
                    }))
                    .test_support(),
            )
            .when(can_add, |bar| bar.child(self.tool("add-button", "plus", "Add files", Command::AddFiles, false, cx)))
            .test_support()
            .into_any_element()
    }

    fn sort_entries(&self) -> Vec<Entry> {
        let sort = self.app.settings().sort;
        let mut entries: Vec<Entry> = SortKey::ALL
            .into_iter()
            .map(|key| Entry::new(key.label(), Choice::SortBy(key)).checked(sort.key == key))
            .collect();
        entries.push(Entry::separator());
        entries.push(Entry::new("Ascending", Choice::SortAscending(true)).checked(sort.ascending));
        entries.push(Entry::new("Descending", Choice::SortAscending(false)).checked(!sort.ascending));
        entries
    }

    pub(crate) fn toggle_view_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_menu.take().is_some() {
            cx.notify();
            return;
        }
        let settings = self.app.settings();
        let (size_now, spacing_now) = (settings.size, settings.spacing);
        let size = cx.new(|_| SliderState::new().min(SIZE_MINIMUM).max(SIZE_MAXIMUM).step(4.0).default_value(size_now));
        let spacing = cx.new(|_| SliderState::new().min(0.0).max(SPACING_MAXIMUM).step(1.0).default_value(spacing_now));
        let subscriptions = [
            cx.subscribe(&size, |this, _, event: &SliderEvent, cx| {
                let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
                let value = value.start();
                this.save(cx, |settings| settings.size = value);
                cx.notify();
            }),
            cx.subscribe(&spacing, |this, _, event: &SliderEvent, cx| {
                let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
                let value = value.start();
                this.save(cx, |settings| settings.spacing = value);
                cx.notify();
            }),
        ];
        let metrics = self.metrics(window);
        let position = gpui_kit::point(px(metrics.content.right() - 290.0), px(TOOLBAR_HEIGHT));
        self.view_menu = Some(ViewMenu { position, size, spacing, _subscriptions: subscriptions });
        cx.notify();
    }

    /// Keeps the sliders in step when the size changes by key or wheel.
    pub(crate) fn sync_view_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.app.settings();
        let (size, spacing) = (settings.size, settings.spacing);
        if let Some(menu) = &self.view_menu {
            menu.size.update(cx, |state, cx| state.set_value(size, window, cx));
            menu.spacing.update(cx, |state, cx| state.set_value(spacing, window, cx));
        }
    }

    pub(crate) fn render_view_menu(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.glass_on(cx) {
            return None;
        }
        let position = self.view_menu.as_ref()?.position;
        let panel = self.view_panel(false, cx)?;
        Some(
            deferred(anchored().position(position).snap_to_window_with_margin(px(8.0)).child(panel))
                .with_priority(1)
                .into_any_element(),
        )
    }

    /// The popover's controls, for either window. In its own window the window draws the frame.
    pub(crate) fn view_panel(&mut self, glass: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.view_menu.as_ref()?;
        let tokens = Tokens::get(cx);
        let tokens = if glass { tokens.on_glass() } else { tokens };
        let settings = self.app.settings().clone();
        let choice = |id: &'static str, label: &'static str, active: bool| {
            div()
                .id(id)
                .flex_1()
                .h(px(26.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(tokens.control_radius)
                .when(active, |choice| choice.bg(tokens.selected))
                .when(!active, |choice| choice.hover(|style| style.bg(tokens.hover)))
                .aria_label(label)
                .child(label)
        };
        let mode_choice = |id, label, mode: ViewMode, command: Command, cx: &mut Context<Self>| {
            choice(id, label, settings.view_mode == mode)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.in_main(window, cx, move |this, window, cx| this.run(command, window, cx));
                }))
                .test_support()
        };
        let fit_choice = |id, label, fit: ImageFit, cx: &mut Context<Self>| {
            choice(id, label, settings.image_fit == fit)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save(cx, |settings| settings.image_fit = fit);
                    cx.notify();
                }))
                .test_support()
        };
        let info = settings.item_info;
        let info_choice = |id, label, active: bool, set: fn(&mut hyve_core::Settings), cx: &mut Context<Self>| {
            choice(id, label, active)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save(cx, set);
                    cx.notify();
                }))
                .test_support()
        };
        let slider = |label: &'static str, state: &Entity<SliderState>| {
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().w(px(54.0)).flex_none().text_color(tokens.muted).child(label))
                .child(div().flex_1().child(Slider::new(state)))
        };
        let segmented = || div().flex().gap(px(2.0));

        let panel = div()
            .id("view-menu")
            .occlude()
            .w(px(280.0))
            .p(px(10.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .when(!glass, |panel| {
                panel.rounded(tokens.panel_radius).bg(tokens.popover).border_1().border_color(tokens.border).shadow_lg()
            })
            .text_color(tokens.foreground)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.view_menu = None;
                cx.notify();
            }))
            .child(
                segmented()
                    .child(mode_choice("mode-grid", "Grid", ViewMode::Grid, Command::ViewGrid, cx))
                    .child(mode_choice("mode-masonry", "Masonry", ViewMode::Masonry, Command::ViewMasonry, cx))
                    .child(mode_choice("mode-list", "List", ViewMode::List, Command::ViewList, cx)),
            )
            .child(slider("Size", &menu.size))
            .child(slider("Spacing", &menu.spacing))
            .when(settings.view_mode == ViewMode::Grid, |panel| {
                panel.child(segmented().child(fit_choice("fit-fill", "Fill", ImageFit::Fill, cx)).child(fit_choice(
                    "fit-fit",
                    "Fit",
                    ImageFit::Fit,
                    cx,
                )))
            })
            .child(widgets::heading("Item info", cx))
            .child(
                segmented()
                    .child(info_choice("info-name", "Name", info.name, |s| s.item_info.name = !s.item_info.name, cx))
                    .child(info_choice("info-tags", "Tags", info.tags, |s| s.item_info.tags = !s.item_info.tags, cx))
                    .child(info_choice(
                        "info-colors",
                        "Colors",
                        info.colors,
                        |s| s.item_info.colors = !s.item_info.colors,
                        cx,
                    ))
                    .child(info_choice(
                        "info-format",
                        "Format",
                        info.format_badge,
                        |s| s.item_info.format_badge = !s.item_info.format_badge,
                        cx,
                    )),
            )
            .test_support();
        Some(panel.into_any_element())
    }
}
