//! The Settings panel: a page list on the left and one module per page.

mod about;
mod appearance;
mod browsing;
mod general;
mod shortcuts;
mod storage;

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, base::TestSupportExt, deferred, div, prelude::FluentBuilder, px, rgba,
};
use hyve_ui::{Tokens, widgets};

use crate::{Hyve, shell::Metrics};

pub(crate) use shortcuts::ShortcutsState;
pub(crate) use storage::StorageState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsPage {
    General,
    Appearance,
    Browsing,
    Shortcuts,
    Storage,
    About,
}

impl SettingsPage {
    const ALL: [SettingsPage; 6] = [
        SettingsPage::General,
        SettingsPage::Appearance,
        SettingsPage::Browsing,
        SettingsPage::Shortcuts,
        SettingsPage::Storage,
        SettingsPage::About,
    ];

    fn title(self) -> &'static str {
        match self {
            SettingsPage::General => "General",
            SettingsPage::Appearance => "Appearance",
            SettingsPage::Browsing => "Browsing",
            SettingsPage::Shortcuts => "Shortcuts",
            SettingsPage::Storage => "Storage",
            SettingsPage::About => "About",
        }
    }
}

pub(crate) struct SettingsPanel {
    pub page: SettingsPage,
    pub shortcuts: ShortcutsState,
    pub storage: StorageState,
    /// Answer of the last update check.
    pub update: Option<String>,
}

/// A setting: its name and explanation on the left, the control on the right.
fn field(title: &'static str, detail: &'static str, control: impl IntoElement, tokens: &Tokens) -> gpui_kit::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(16.0))
        .py(px(10.0))
        .border_b_1()
        .border_color(tokens.border)
        .child(div().flex_1().min_w_0().child(title).when(!detail.is_empty(), |text| {
            text.child(div().text_size(px(12.0)).text_color(tokens.muted).child(detail))
        }))
        .child(control)
}

impl Hyve {
    pub(crate) fn open_settings(&mut self, page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.view_menu = None;
        self.dialog = None;
        self.preview = None;
        window.focus(&self.focus, cx);
        let shortcuts = ShortcutsState::new(window, cx);
        let storage = StorageState::new(&self.app, window, cx);
        self.settings_panel = Some(SettingsPanel { page, shortcuts, storage, update: None });
        cx.notify();
    }

    /// A row of choices where one is picked.
    fn choices<T: Copy + PartialEq + 'static>(
        &self,
        id: &'static str,
        current: T,
        options: &[(&'static str, T)],
        pick: fn(&mut Hyve, T, &mut Window, &mut Context<Hyve>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tokens = Tokens::get(cx);
        div()
            .flex()
            .flex_none()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(tokens.control_radius)
            .border_1()
            .border_color(tokens.border)
            .children(options.iter().enumerate().map(|(index, (label, value))| {
                let value = *value;
                div()
                    .id((id, index))
                    .h(px(24.0))
                    .px(px(10.0))
                    .flex()
                    .items_center()
                    .rounded(tokens.control_radius)
                    .when(value == current, |choice| choice.bg(tokens.selected))
                    .when(value != current, |choice| choice.hover(|style| style.bg(tokens.hover)))
                    .aria_label(*label)
                    .child(*label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        pick(this, value, window, cx);
                        cx.notify();
                    }))
                    .test_support()
            }))
            .into_any_element()
    }

    fn switch(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        on: bool,
        set: fn(&mut Hyve, bool, &mut Window, &mut Context<Hyve>),
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
            .when(on, |track| track.justify_end())
            .aria_label(label.into())
            .child(div().size(px(16.0)).rounded_full().bg(gpui_kit::white()))
            .on_click(cx.listener(move |this, _, window, cx| {
                set(this, !on, window, cx);
                cx.notify();
            }))
            .test_support()
            .into_any_element()
    }

    pub(crate) fn render_settings(
        &mut self,
        metrics: &Metrics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let page = self.settings_panel.as_ref()?.page;
        let tokens = Tokens::get(cx);
        let width = (metrics.window.0 - 80.0).min(760.0);
        let height = (metrics.window.1 - 112.0).min(560.0);
        let pages = SettingsPage::ALL.into_iter().enumerate().map(|(index, other)| {
            widgets::row(("settings-page", index), other == page, cx)
                .aria_label(other.title())
                .child(other.title())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(panel) = &mut this.settings_panel {
                        panel.page = other;
                        panel.shortcuts.stop();
                        cx.notify();
                    }
                }))
                .test_support()
        });
        let pages: Vec<_> = pages.collect();
        let body = match page {
            SettingsPage::General => self.general_page(cx),
            SettingsPage::Appearance => self.appearance_page(cx),
            SettingsPage::Browsing => self.browsing_page(cx),
            SettingsPage::Shortcuts => self.shortcuts_page(cx),
            SettingsPage::Storage => self.storage_page(window, cx),
            SettingsPage::About => self.about_page(cx),
        };
        let panel = div()
            .id("settings-panel")
            .occlude()
            .w(px(width))
            .h(px(height))
            .flex()
            .overflow_hidden()
            .rounded(tokens.panel_radius)
            .bg(tokens.surface)
            .border_1()
            .border_color(tokens.border)
            .shadow_xl()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(px(168.0))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .p(px(8.0))
                    .bg(tokens.surface_raised)
                    // GPUI clips to a rectangle, so this corner needs its own rounding.
                    .rounded_l(tokens.panel_radius)
                    .border_r_1()
                    .border_color(tokens.border)
                    .child(widgets::heading("Settings", cx))
                    .children(pages),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_between()
                            .pl(px(20.0))
                            .pr(px(8.0))
                            .h(px(44.0))
                            .child(div().text_size(px(15.0)).child(page.title()))
                            .child(
                                widgets::icon_button("settings-close", "x", "Close settings", false, cx)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.settings_panel = None;
                                        window.focus(&this.focus, cx);
                                        cx.notify();
                                    }))
                                    .test_support(),
                            ),
                    )
                    .child(
                        div()
                            .id(("settings-body", page as usize))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(20.0))
                            .pb(px(20.0))
                            .flex()
                            .flex_col()
                            .child(body)
                            .test_support(),
                    ),
            )
            .test_support();
        Some(
            deferred(widgets::fade_in(
                "settings-in",
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(metrics.window.0))
                    .h(px(metrics.window.1))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0x00000066))
                    .child(div().absolute().left_0().right_0().bottom_0().top(px(44.0)).occlude())
                    .child(panel),
                self.gallery.animate,
            ))
            .with_priority(1)
            .into_any_element(),
        )
    }
}
