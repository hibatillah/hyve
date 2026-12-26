//! The Settings panel: search and pages on the left; each page is cards of divided rows.

mod about;
mod appearance;
mod browsing;
mod general;
mod shortcuts;
mod storage;

use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    base::TestSupportExt,
    component::input::{Input, InputEvent, InputState},
    deferred, div,
    prelude::FluentBuilder,
    px, rgba,
};
use hyve_ui::{Tokens, icon, widgets};

use crate::{Hyve, shell::Metrics};

pub(crate) use shortcuts::ShortcutsState;
pub(crate) use storage::{StorageState, Transfer};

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

    fn icon(self) -> &'static str {
        match self {
            SettingsPage::General => "settings",
            SettingsPage::Appearance => "palette",
            SettingsPage::Browsing => "layout-grid",
            SettingsPage::Shortcuts => "keyboard",
            SettingsPage::Storage => "cloud",
            SettingsPage::About => "info",
        }
    }
}

pub(crate) struct SettingsPanel {
    pub page: SettingsPage,
    pub shortcuts: ShortcutsState,
    pub storage: StorageState,
    /// Answer of the last update check.
    pub update: Option<String>,
    search: Entity<InputState>,
    _searching: Subscription,
}

/// One line of a card: a name and explanation on the left, a control on the right or below.
#[derive(Default)]
pub(super) struct Row {
    title: SharedString,
    detail: SharedString,
    control: Option<AnyElement>,
    below: Option<AnyElement>,
    /// Other words the search finds this row by.
    keywords: String,
}

impl Row {
    pub fn new(title: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self { title: title.into(), control: Some(control.into_any_element()), ..Default::default() }
    }

    /// A row that is only its content, across the whole card.
    pub fn content(content: impl IntoElement) -> Self {
        Self { below: Some(content.into_any_element()), ..Default::default() }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn keywords(mut self, keywords: impl Into<String>) -> Self {
        self.keywords = keywords.into();
        self
    }

    fn matches(&self, wanted: &str, heading: &str) -> bool {
        [self.title.as_ref(), self.detail.as_ref(), self.keywords.as_str(), heading]
            .iter()
            .any(|text| text.to_lowercase().contains(wanted))
    }
}

pub(super) struct Section {
    title: SharedString,
    rows: Vec<Row>,
}

impl Section {
    pub fn new(title: impl Into<SharedString>, rows: Vec<Row>) -> Self {
        Self { title: title.into(), rows }
    }
}

fn card(section: Section, tokens: &Tokens) -> gpui_kit::Div {
    let rows = section.rows.into_iter().enumerate().map(|(index, row)| {
        let titled = !row.title.is_empty();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(10.0))
            .px(px(14.0))
            .py(px(12.0))
            .when(index > 0, |line| line.border_t_1().border_color(tokens.border))
            .when(titled, |line| {
                line.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.0))
                        .child(div().flex_1().min_w_0().child(row.title).when(!row.detail.is_empty(), |text| {
                            text.child(
                                div()
                                    .text_size(px(hyve_ui::size::TEXT_SMALL))
                                    .text_color(tokens.muted)
                                    .child(row.detail),
                            )
                        }))
                        .children(row.control),
                )
            })
            .children(row.below)
    });
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(6.0))
        .when(!section.title.is_empty(), |block| {
            block.child(
                div()
                    .px(px(4.0))
                    .text_size(px(hyve_ui::size::TEXT_SMALL))
                    .text_color(tokens.muted)
                    .child(section.title),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(tokens.panel_radius)
                .bg(tokens.surface)
                .border_1()
                .border_color(tokens.border)
                .children(rows),
        )
}

impl Hyve {
    pub(crate) fn open_settings(&mut self, page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.view_menu = None;
        self.dialog = None;
        self.preview = None;
        window.focus(&self.focus, cx);
        let storage = StorageState::new(&self.app, window, cx);
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
        let searching = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let shortcuts = ShortcutsState::default();
        self.settings_panel =
            Some(SettingsPanel { page, shortcuts, storage, update: None, search, _searching: searching });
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
        widgets::segmented(cx)
            .flex_none()
            .children(options.iter().enumerate().map(|(index, (label, value))| {
                let value = *value;
                widgets::segment((id, index), *label, value == current, cx)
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
        widgets::switch(id, label, on, cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                set(this, !on, window, cx);
                cx.notify();
            }))
            .test_support()
            .into_any_element()
    }

    fn page_sections(&mut self, page: SettingsPage, cx: &mut Context<Self>) -> Vec<Section> {
        match page {
            SettingsPage::General => self.general_page(cx),
            SettingsPage::Appearance => self.appearance_page(cx),
            SettingsPage::Browsing => self.browsing_page(cx),
            SettingsPage::Shortcuts => self.shortcuts_page(cx),
            SettingsPage::Storage => self.storage_page(cx),
            SettingsPage::About => self.about_page(cx),
        }
    }

    /// The rows of every page that mention `wanted`.
    fn found_sections(&mut self, wanted: &str, cx: &mut Context<Self>) -> Vec<Section> {
        let mut found = Vec::new();
        for page in SettingsPage::ALL {
            for section in self.page_sections(page, cx) {
                let heading = if section.title.is_empty() {
                    page.title().to_string()
                } else {
                    format!("{} · {}", page.title(), section.title)
                };
                let rows: Vec<Row> = section
                    .rows
                    .into_iter()
                    .filter(|row| !row.title.is_empty() && row.matches(wanted, &heading))
                    .collect();
                if !rows.is_empty() {
                    found.push(Section::new(heading, rows));
                }
            }
        }
        found
    }

    pub(crate) fn render_settings(&mut self, metrics: &Metrics, cx: &mut Context<Self>) -> Option<AnyElement> {
        let panel = self.settings_panel.as_ref()?;
        let page = panel.page;
        let search = panel.search.clone();
        let wanted = search.read(cx).value().trim().to_lowercase();
        let tokens = Tokens::get(cx);
        let width = (metrics.window.0 - 80.0).min(880.0);
        let height = (metrics.window.1 - 80.0).min(660.0);
        let pages = SettingsPage::ALL.into_iter().enumerate().map(|(index, other)| {
            widgets::row(("settings-page", index), other == page && wanted.is_empty(), cx)
                .aria_label(other.title())
                .child(icon(other.icon(), 16.0).text_color(tokens.muted))
                .child(other.title())
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(panel) = &mut this.settings_panel {
                        panel.page = other;
                        panel.shortcuts.stop();
                        panel.search.update(cx, |search, cx| search.set_value("", window, cx));
                        cx.notify();
                    }
                }))
                .test_support()
        });
        let pages: Vec<_> = pages.collect();
        let sections = if wanted.is_empty() { self.page_sections(page, cx) } else { self.found_sections(&wanted, cx) };
        let title = if wanted.is_empty() { page.title() } else { "Search results" };
        let nothing = sections.is_empty();
        let body: Vec<_> = sections.into_iter().map(|section| card(section, &tokens)).collect();
        let panel = div()
            .id("settings-panel")
            .occlude()
            .w(px(width))
            .h(px(height))
            .flex()
            .overflow_hidden()
            .rounded(tokens.panel_radius)
            .bg(tokens.content)
            .border_1()
            .border_color(tokens.border)
            .shadow_xl()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .w(px(212.0))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .p(px(8.0))
                    .bg(tokens.sidebar)
                    // GPUI clips to a rectangle, so this corner needs its own rounding.
                    .rounded_l(tokens.panel_radius)
                    .child(
                        div()
                            .id("settings-search")
                            .pb(px(8.0))
                            .child(
                                Input::new(&search)
                                    .prefix(icon("search", 14.0).text_color(tokens.muted))
                                    .cleanable(true),
                            )
                            .test_support(),
                    )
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
                            .pl(px(24.0))
                            .pr(px(8.0))
                            .h(px(52.0))
                            .child(div().text_size(px(18.0)).child(title))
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
                            .gap(px(16.0))
                            .children(body)
                            .when(nothing, |body| {
                                body.child(div().text_color(tokens.muted).child("No setting matches."))
                            })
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
