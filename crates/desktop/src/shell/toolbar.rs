//! The two bars floating over the gallery, and the View popover.

use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels, Point,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, anchored, base::TestSupportExt,
    component::input::Input, deferred, div, prelude::FluentBuilder, px,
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
    shell::window_buttons,
    shell::{GAP, Metrics, TOOLBAR_HEIGHT},
};

const VIEW_WIDTH: f32 = 340.0;

/// A rounded bar that floats over the gallery. Solid: GPUI cannot blur behind an element.
pub(crate) fn floating_bar(tokens: &Tokens) -> Div {
    div()
        .h(px(TOOLBAR_HEIGHT))
        .flex()
        .items_center()
        .gap(px(2.0))
        .px(px(6.0))
        .rounded(tokens.panel_radius)
        .bg(tokens.sidebar)
        .border_1()
        .border_color(tokens.border)
        .shadow_md()
        .occlude()
}

pub(crate) struct ViewMenu {
    pub(super) position: Point<Pixels>,
}

impl Hyve {
    fn title(&self) -> String {
        let library = self.app.library();
        match self.browse.page {
            Page::Folders => "Folders".into(),
            Page::Tags => "Tags".into(),
            Page::Items(View::RecentlyUsed) => "Recently used".into(),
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

    pub(super) fn tool(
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

    pub(crate) fn render_toolbar(
        &mut self,
        metrics: &Metrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::get(cx);
        let count = match self.browse.page {
            Page::Items(_) => Some(self.order.len()),
            Page::Folders | Page::Tags => None,
        };
        let selected = self.selection.len();
        let settings = self.app.settings();
        let left_hidden = !settings.left_sidebar_visible || metrics.left == 0.0;
        // With the right sidebar closed, the bar extends behind the window buttons.
        let holds_window_buttons = metrics.right == 0.0 && (!window.is_fullscreen() || self.pointer_at_top);
        let can_add = self.browse.destination().is_ok();
        // Narrow windows lose the search box's width first.
        let search_width = (metrics.content.width - 520.0).clamp(140.0, 240.0);
        let filters = if metrics.filters_inline { self.filter_buttons(cx) } else { Vec::new() };

        let left = floating_bar(&tokens)
            .min_w_0()
            .when(left_hidden, |bar| {
                bar.child(self.tool("show-left", "panel-left", "Show left sidebar", Command::LeftSidebar, false, cx))
                    .child(self.tool("open-settings", "settings", "Settings", Command::OpenSettings, false, cx))
                    .when(can_add, |bar| {
                        bar.child(self.tool("add-button", "plus", "Add files", Command::AddFiles, false, cx))
                    })
            })
            .child(div().min_w_0().max_w(px(200.0)).truncate().px(px(8.0)).child(self.title()))
            .when_some(count, |bar, count| {
                bar.child(
                    div()
                        .flex_none()
                        .mr(px(8.0))
                        .text_color(tokens.muted)
                        .text_size(px(hyve_ui::size::TEXT_SMALL))
                        .child(if selected > 1 {
                            format!("{selected} of {count} selected")
                        } else if count == 1 {
                            "1 item".into()
                        } else {
                            format!("{count} items")
                        }),
                )
            })
            .child(
                div()
                    .id("search-box")
                    .w(px(search_width))
                    .h(px(hyve_ui::size::CONTROL))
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
            );
        let right = floating_bar(&tokens)
            .flex_none()
            .children(filters)
            .child(self.tool("filter-button", "list-filter", "Filters", Command::OpenFilters, self.filter_bar, cx))
            .child(self.tool("view-button", "layout-grid", "View", Command::ViewMenu, self.view_menu.is_some(), cx))
            .when(holds_window_buttons, |bar| bar.child(div().flex_none().w(px(window_buttons::ROW))))
            .id("toolbar-actions")
            .test_support();

        div()
            .id("toolbar")
            .absolute()
            .left_0()
            .top(px(GAP))
            .w(px(metrics.content.width))
            .h(px(TOOLBAR_HEIGHT))
            .flex()
            .pl(px(GAP))
            .pr(px(GAP))
            .child(left)
            // Empty space moves the window.
            .child(div().flex_1().h_full().min_w(px(8.0)).window_control_area(WindowControlArea::Drag))
            .child(right)
            .test_support()
            .into_any_element()
    }

    pub(crate) fn toggle_view_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_menu.take().is_some() {
            cx.notify();
            return;
        }
        let metrics = self.metrics(window);
        let right = metrics.content.right() - if metrics.right == 0.0 { window_buttons::WIDTH + GAP } else { 0.0 };
        let position = gpui_kit::point(px(right - VIEW_WIDTH - GAP), px(GAP * 2.0 + TOOLBAR_HEIGHT));
        self.view_menu = Some(ViewMenu { position });
        cx.notify();
    }

    pub(crate) fn render_view_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.glass_on(cx) {
            return None;
        }
        let position = self.view_menu.as_ref()?.position;
        let panel = self.view_panel(false, window, cx)?;
        Some(
            deferred(anchored().position(position).snap_to_window_with_margin(px(8.0)).child(panel))
                .with_priority(1)
                .into_any_element(),
        )
    }

    /// Grid, Masonry, and List as small drawings of themselves.
    pub(crate) fn view_picture(&self, mode: ViewMode, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let (id, label, command) = match mode {
            ViewMode::Grid => ("mode-grid", "Grid", Command::ViewGrid),
            ViewMode::Masonry => ("mode-masonry", "Masonry", Command::ViewMasonry),
            ViewMode::List => ("mode-list", "List", Command::ViewList),
        };
        let chosen = self.app.settings().view_mode == mode;
        let block =
            |width: f32, height: f32| div().w(px(width)).h(px(height)).rounded(px(2.0)).bg(tokens.border_strong);
        let drawing =
            match mode {
                ViewMode::Grid => div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children((0..2).map(|_| div().flex().gap(px(4.0)).children((0..3).map(|_| block(22.0, 18.0))))),
                ViewMode::Masonry => {
                    div().flex().gap(px(4.0)).children([[24.0, 14.0], [14.0, 24.0], [19.0, 19.0]].map(|heights| {
                        div().flex().flex_col().gap(px(4.0)).children(heights.map(|height| block(22.0, height)))
                    }))
                }
                ViewMode::List => div().flex().flex_col().gap(px(4.0)).children((0..3).map(|_| {
                    div().flex().items_center().gap(px(4.0)).child(block(11.0, 11.0)).child(block(59.0, 5.0))
                })),
            };
        div()
            .id(id)
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.0))
            .aria_label(label)
            .child(
                div()
                    .w_full()
                    .h(px(62.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(tokens.control_radius)
                    .border_2()
                    .border_color(if chosen { tokens.accent } else { tokens.border })
                    .hover(|style| style.bg(tokens.hover))
                    .child(drawing),
            )
            .child(div().text_color(if chosen { tokens.accent } else { tokens.muted }).child(label))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.in_main(window, cx, move |this, window, cx| this.run(command, window, cx));
            }))
            .test_support()
            .into_any_element()
    }

    /// The popover's controls, for either window. In its own window the window draws the frame.
    pub(crate) fn view_panel(
        &mut self,
        glass: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.view_menu.as_ref()?;
        let tokens = Tokens::get(cx);
        let tokens = if glass { tokens.on_glass() } else { tokens };
        let settings = self.app.settings().clone();
        let heading = |name: &'static str, text: &'static str| {
            div()
                .w(px(86.0))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_color(tokens.muted)
                .child(icon(name, 14.0))
                .child(text)
        };

        let this = cx.entity();
        let slider = |ids: [&'static str; 3],
                      symbol: &'static str,
                      label: &'static str,
                      value: f32,
                      (minimum, maximum, step): (f32, f32, f32),
                      set: fn(&mut hyve_core::Settings, f32),
                      cx: &mut Context<Self>| {
            let this = this.clone();
            let part = (value - minimum) / (maximum - minimum);
            let control = hyve_ui::Slider::new(ids[0], label, part, move |part, _, cx| {
                let value = ((minimum + part * (maximum - minimum)) / step).round() * step;
                this.update(cx, |this, cx| {
                    this.save(cx, |settings| set(settings, value));
                    cx.notify();
                });
            });
            let nudge = |id: &'static str, name: &'static str, by: f32, cx: &mut Context<Self>| {
                let next = (value + by).clamp(minimum, maximum);
                widgets::icon_button(id, name, format!("{label} {name}"), false, cx)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save(cx, |settings| set(settings, next));
                        cx.notify();
                    }))
                    .test_support()
            };
            div()
                .flex()
                .items_center()
                .gap(px(4.0))
                .child(heading(symbol, label))
                .child(nudge(ids[1], "minus", -step * 4.0, cx))
                .child(div().flex_1().child(control))
                .child(nudge(ids[2], "plus", step * 4.0, cx))
        };

        let fit = |id: &'static str, label: &'static str, value: ImageFit, cx: &mut Context<Self>| {
            widgets::segment(id, label, settings.image_fit == value, cx)
                .flex_1()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save(cx, |settings| settings.image_fit = value);
                    cx.notify();
                }))
                .test_support()
        };

        let pill = |id: gpui_kit::ElementId,
                    symbol: Option<&'static str>,
                    label: &'static str,
                    active: bool,
                    set: Box<dyn Fn(&mut hyve_core::Settings)>,
                    cx: &mut Context<Self>| {
            div()
                .id(id)
                .h(px(28.0))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.0))
                .px(px(10.0))
                .rounded(tokens.chip_radius)
                .border_1()
                .border_color(if active { tokens.accent } else { tokens.border })
                .when(active, |pill| pill.bg(tokens.selected))
                .when(!active, |pill| pill.text_color(tokens.muted).hover(|style| style.bg(tokens.hover)))
                .aria_label(label)
                .when_some(symbol, |pill, name| pill.child(icon(name, 13.0)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save(cx, |settings| set(settings));
                    this.changed(cx);
                }))
                .test_support()
        };

        let info = settings.item_info;
        let info_pills = [
            (
                "info-name",
                "type",
                "Name",
                info.name,
                (|s| s.item_info.name = !s.item_info.name) as fn(&mut hyve_core::Settings),
            ),
            ("info-tags", "tag", "Tags", info.tags, |s| s.item_info.tags = !s.item_info.tags),
            ("info-colors", "palette", "Colors", info.colors, |s| s.item_info.colors = !s.item_info.colors),
            ("info-format", "file-type", "Format", info.format_badge, |s| {
                s.item_info.format_badge = !s.item_info.format_badge
            }),
            ("info-rating", "star", "Rating", info.rating, |s| s.item_info.rating = !s.item_info.rating),
        ]
        .map(|(id, symbol, label, active, set): (_, _, _, _, fn(&mut hyve_core::Settings))| {
            pill(id.into(), Some(symbol), label, active, Box::new(set), cx)
        });
        let sort = settings.sort;
        let sort_pills = SortKey::ALL.into_iter().enumerate().map(|(index, key)| {
            let set = Box::new(move |settings: &mut hyve_core::Settings| settings.sort.key = key);
            pill(("sort-key", index).into(), None, key.label(), sort.key == key, set, cx)
        });
        let sort_pills: Vec<_> = sort_pills.collect();
        let direction =
            |id: &'static str, name: &'static str, label: &'static str, ascending: bool, cx: &mut Context<Self>| {
                widgets::icon_button(id, name, label, sort.ascending == ascending, cx)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.save(cx, |settings| settings.sort.ascending = ascending);
                        this.changed(cx);
                    }))
                    .test_support()
            };
        let translucent = widgets::switch("view-translucent", "Translucent background", settings.translucent, cx)
            .on_click(cx.listener(|this, _, window, cx| {
                this.in_main(window, cx, |this, window, cx| {
                    let value = !this.app.settings().translucent;
                    this.save(cx, |settings| settings.translucent = value);
                    this.refresh_theme(window, cx);
                });
            }))
            .test_support();

        let height = f32::from(window.viewport_size().height);
        let panel = div()
            .id("view-menu")
            .occlude()
            .w(px(VIEW_WIDTH))
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .when(!glass, |panel| {
                panel
                    .max_h(px(height - 80.0))
                    .overflow_y_scroll()
                    .rounded(tokens.panel_radius)
                    .bg(tokens.popover)
                    .border_1()
                    .border_color(tokens.border)
                    .shadow_lg()
            })
            .text_color(tokens.foreground)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.view_menu = None;
                cx.notify();
            }))
            .child(div().flex().gap(px(10.0)).children(
                [ViewMode::Grid, ViewMode::Masonry, ViewMode::List].map(|mode| self.view_picture(mode, &tokens, cx)),
            ))
            .child(slider(
                ["view-size", "size-minus", "size-plus"],
                "maximize-2",
                "Size",
                settings.size,
                (SIZE_MINIMUM, SIZE_MAXIMUM, 4.0),
                |s, v| s.size = v,
                cx,
            ))
            .child(slider(
                ["view-spacing", "spacing-minus", "spacing-plus"],
                "move-horizontal",
                "Spacing",
                settings.spacing,
                (0.0, SPACING_MAXIMUM, 1.0),
                |s, v| s.spacing = v,
                cx,
            ))
            .when(settings.view_mode == ViewMode::Grid, |panel| {
                panel.child(div().flex().items_center().gap(px(4.0)).child(heading("crop", "Images")).child(
                    widgets::segmented(cx).flex_1().child(fit("fit-fill", "Fill", ImageFit::Fill, cx)).child(fit(
                        "fit-fit",
                        "Fit",
                        ImageFit::Fit,
                        cx,
                    )),
                ))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(heading("arrow-up-down", "Sort by"))
                    .child(div().flex_1())
                    .child(direction("sort-ascending", "arrow-up", "Ascending", true, cx))
                    .child(direction("sort-descending", "arrow-down", "Descending", false, cx)),
            )
            .child(div().flex().flex_wrap().gap(px(6.0)).mt(px(-8.0)).children(sort_pills))
            .child(heading("info", "Item info").w_full())
            .child(div().flex().flex_wrap().gap(px(6.0)).mt(px(-6.0)).children(info_pills))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(heading("blend", "Translucent").w(px(200.0)))
                    .child(translucent),
            )
            .test_support();
        Some(panel.into_any_element())
    }
}
