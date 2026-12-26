//! The search box and the filter bar above the gallery.

use gpui_kit::{Hsla, Rgba, component::color_picker::ColorPicker};
use std::path::PathBuf;

use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyElement, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window,
    base::TestSupportExt,
    component::input::{InputEvent, InputState},
    div,
    prelude::FluentBuilder,
    px, rgb,
};
use hyve_core::{
    DAY_MILLIS, ItemId, MediaKind, Rgb,
    filter::{Presence, Range, Shape},
    now_millis,
};
use hyve_ui::{Tokens, icon, widgets};

use crate::{
    Hyve,
    shell::menu::{Choice, Entry},
    shell::{FILTER_BAR_HEIGHT, Metrics},
};

const COLORS: [u32; 18] = [
    0xe53935, 0xfb8c00, 0xfdd835, 0x7cb342, 0x2e7d32, 0x00897b, 0x00acc1, 0x1e88e5, 0x283593, 0x8e24aa, 0xd81b60,
    0xf48fb1, 0x6d4c41, 0xd7ccc8, 0x000000, 0x616161, 0xbdbdbd, 0xffffff,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Dimensions,
    FileSize,
    Added,
    Modified,
    Taken,
}

impl Field {
    fn title(self) -> &'static str {
        match self {
            Field::Dimensions => "Dimensions",
            Field::FileSize => "File size",
            Field::Added => "Date added",
            Field::Modified => "Date modified",
            Field::Taken => "Date taken",
        }
    }

    /// The ranges offered for this field.
    fn choices(self, now: i64) -> Vec<(&'static str, Range)> {
        const KILOBYTE: i64 = 1024;
        const MEGABYTE: i64 = 1024 * 1024;
        match self {
            Field::Dimensions => vec![
                ("Under 800 px", Range::below(800)),
                ("800 to 1999 px", Range::between(800, 1999)),
                ("2000 to 3999 px", Range::between(2000, 3999)),
                ("4000 px and up", Range::at_least(4000)),
            ],
            Field::FileSize => vec![
                ("Under 500 KB", Range::below(500 * KILOBYTE)),
                ("500 KB to 2 MB", Range::between(500 * KILOBYTE, 2 * MEGABYTE)),
                ("2 to 10 MB", Range::between(2 * MEGABYTE + 1, 10 * MEGABYTE)),
                ("Over 10 MB", Range::at_least(10 * MEGABYTE + 1)),
            ],
            Field::Added | Field::Modified | Field::Taken => vec![
                ("Last 24 hours", Range::at_least(now - DAY_MILLIS)),
                ("Last 7 days", Range::at_least(now - 7 * DAY_MILLIS)),
                ("Last 30 days", Range::at_least(now - 30 * DAY_MILLIS)),
                ("Last year", Range::at_least(now - 365 * DAY_MILLIS)),
                ("Older than a year", Range::below(now - 365 * DAY_MILLIS)),
            ],
        }
    }
}

/// A picked range; `None` clears the field.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RangeChoice {
    field: Field,
    range: Option<(usize, Range)>,
}

/// Which preset each range filter came from, for its chip.
#[derive(Default)]
pub(crate) struct RangeNames {
    names: Vec<(Field, &'static str)>,
}

#[derive(Clone, Copy, Debug)]
enum Category {
    Color,
    Tags,
    Folders,
    Format,
    Shape,
    Range(Field),
    Note,
    Link,
}

impl Category {
    const ALL: [Category; 12] = [
        Category::Color,
        Category::Tags,
        Category::Folders,
        Category::Format,
        Category::Shape,
        Category::Range(Field::Dimensions),
        Category::Range(Field::FileSize),
        Category::Range(Field::Added),
        Category::Range(Field::Modified),
        Category::Range(Field::Taken),
        Category::Note,
        Category::Link,
    ];

    fn title(self) -> &'static str {
        match self {
            Category::Color => "Color",
            Category::Tags => "Tags",
            Category::Folders => "Folders",
            Category::Format => "Format",
            Category::Shape => "Shape",
            Category::Range(field) => field.title(),
            Category::Note => "Note",
            Category::Link => "Link",
        }
    }
}

fn color_name(color: u32) -> String {
    Rgb((color >> 16) as u8, (color >> 8) as u8, color as u8).to_hex()
}

fn toggle<T: PartialEq>(list: &mut Vec<T>, value: T) {
    match list.iter().position(|other| *other == value) {
        Some(index) => {
            list.remove(index);
        }
        None => list.push(value),
    }
}

impl Hyve {
    pub(crate) fn search_event(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let text = input.read(cx).value().to_string();
                if text != self.browse.text {
                    self.browse.text = text;
                    if self.browse.view().is_none() {
                        self.go(crate::search::browse::Page::Items(hyve_core::View::All), cx);
                    }
                    self.changed(cx);
                }
            }
            InputEvent::PressEnter { .. } => window.focus(&self.focus, cx),
            _ => {}
        }
    }

    pub(crate) fn clear_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.browse.clear_narrowing();
        self.range_names = RangeNames::default();
        self.search.update(cx, |search, cx| search.set_value("", window, cx));
        self.changed(cx);
    }

    /// A picture dropped on the search box finds items with similar colors.
    pub(crate) fn search_by_picture(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let load =
            cx.background_spawn(
                async move { hyve_media::decode(&path, 256).map(|picture| hyve_media::palette(&picture)) },
            );
        cx.spawn(async move |this, cx| {
            let colors = load.await;
            let _ = this.update(cx, |this, cx| match colors {
                Ok(colors) => this.show_similar(colors, cx),
                Err(error) => this.failed(&error, cx),
            });
        })
        .detach();
    }

    pub(crate) fn search_like_item(&mut self, id: ItemId, cx: &mut Context<Self>) {
        if let Some(colors) = self.app.item(id).map(|item| item.colors.clone()) {
            self.show_similar(colors, cx);
        }
    }

    fn show_similar(&mut self, colors: Vec<hyve_core::PaletteColor>, cx: &mut Context<Self>) {
        self.browse.similar = Some(colors);
        self.filter_bar = true;
        if self.browse.view().is_none() {
            self.browse.go(crate::search::browse::Page::Items(hyve_core::View::All));
        }
        self.changed(cx);
    }

    /// Filters by any color from the picker; dragging a slider replaces its own last pick.
    pub(crate) fn pick_color(&mut self, color: Hsla, cx: &mut Context<Self>) {
        let color = Rgba::from(color);
        let channel = |value: f32| (value * 255.0).round() as u8;
        let picked = Rgb(channel(color.r), channel(color.g), channel(color.b));
        let previous = self.picked_color.replace(picked);
        self.browse.filter.colors.retain(|color| Some(*color) != previous && *color != picked);
        self.browse.filter.colors.push(picked);
        self.filter_bar = true;
        self.changed(cx);
    }

    pub(crate) fn filter_color(&mut self, color: Rgb, cx: &mut Context<Self>) {
        if !self.browse.filter.colors.contains(&color) {
            self.browse.filter.colors.push(color);
            self.filter_bar = true;
            self.changed(cx);
        }
    }

    pub(crate) fn choose_filter(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let filter = &mut self.browse.filter;
        match choice {
            Choice::FilterTag(tag) => toggle(&mut filter.tag_ids, tag),
            Choice::FilterFolder(folder) => toggle(&mut filter.folder_ids, folder),
            Choice::FilterFormat(format) => toggle(&mut filter.formats, format),
            Choice::FilterShape(shape) => toggle(&mut filter.shapes, shape),
            Choice::FilterColor(color) => {
                toggle(&mut filter.colors, Rgb((color >> 16) as u8, (color >> 8) as u8, color as u8));
            }
            Choice::FilterNote(presence) => filter.note = presence,
            Choice::FilterLink(presence) => filter.link = presence,
            Choice::FilterRange(RangeChoice { field, range }) => {
                let value = range.map(|(_, range)| range);
                match field {
                    Field::Dimensions => filter.dimensions = value,
                    Field::FileSize => filter.file_size = value,
                    Field::Added => filter.date_added = value,
                    Field::Modified => filter.date_modified = value,
                    Field::Taken => filter.date_taken = value,
                }
                self.range_names.names.retain(|(other, _)| *other != field);
                if let Some((index, _)) = range {
                    self.range_names.names.push((field, field.choices(now_millis())[index].0));
                }
            }
            _ => return,
        }
        self.changed(cx);
    }

    fn range_of(&self, field: Field) -> Option<Range> {
        let filter = &self.browse.filter;
        match field {
            Field::Dimensions => filter.dimensions,
            Field::FileSize => filter.file_size,
            Field::Added => filter.date_added,
            Field::Modified => filter.date_modified,
            Field::Taken => filter.date_taken,
        }
    }

    fn category_entries(&self, category: Category) -> Vec<Entry> {
        let library = self.app.library();
        let filter = &self.browse.filter;
        match category {
            Category::Color => COLORS
                .iter()
                .map(|color| {
                    let rgb = Rgb((color >> 16) as u8, (color >> 8) as u8, *color as u8);
                    Entry::new(color_name(*color), Choice::FilterColor(*color))
                        .swatch(*color)
                        .checked(filter.colors.contains(&rgb))
                        .keep_open()
                })
                .collect(),
            Category::Tags => library
                .tags
                .iter()
                .map(|tag| {
                    Entry::new(tag.name.clone(), Choice::FilterTag(tag.id))
                        .checked(filter.tag_ids.contains(&tag.id))
                        .keep_open()
                })
                .collect(),
            Category::Folders => library
                .folders
                .iter()
                .map(|folder| {
                    Entry::new(library.folder_path(folder.id), Choice::FilterFolder(folder.id))
                        .checked(filter.folder_ids.contains(&folder.id))
                        .keep_open()
                })
                .collect(),
            Category::Format => [
                MediaKind::Png,
                MediaKind::Jpeg,
                MediaKind::Webp,
                MediaKind::Gif,
                MediaKind::Svg,
                MediaKind::Avif,
                MediaKind::Mp4,
            ]
            .into_iter()
            .map(|kind| {
                Entry::new(kind.label(), Choice::FilterFormat(kind)).checked(filter.formats.contains(&kind)).keep_open()
            })
            .collect(),
            Category::Shape => Shape::ALL
                .into_iter()
                .map(|shape| {
                    Entry::new(shape.label(), Choice::FilterShape(shape))
                        .checked(filter.shapes.contains(&shape))
                        .keep_open()
                })
                .collect(),
            Category::Range(field) => {
                let current = self.range_of(field);
                let chosen = self.range_names.names.iter().find(|(other, _)| *other == field);
                let mut entries: Vec<Entry> = field
                    .choices(now_millis())
                    .into_iter()
                    .enumerate()
                    .map(|(index, (name, range))| {
                        Entry::new(name, Choice::FilterRange(RangeChoice { field, range: Some((index, range)) }))
                            .checked(current.is_some() && chosen.is_some_and(|(_, chosen)| *chosen == name))
                    })
                    .collect();
                entries.push(
                    Entry::new("Any", Choice::FilterRange(RangeChoice { field, range: None }))
                        .checked(current.is_none()),
                );
                entries
            }
            Category::Note | Category::Link => {
                let (current, wrap): (_, fn(Option<Presence>) -> Choice) = match category {
                    Category::Note => (filter.note, Choice::FilterNote),
                    _ => (filter.link, Choice::FilterLink),
                };
                let what = category.title().to_lowercase();
                vec![
                    Entry::new(format!("Has a {what}"), wrap(Some(Presence::Has)))
                        .checked(current == Some(Presence::Has)),
                    Entry::new(format!("No {what}"), wrap(Some(Presence::Missing)))
                        .checked(current == Some(Presence::Missing)),
                    Entry::new("Any", wrap(None)).checked(current.is_none()),
                ]
            }
        }
    }

    /// The active filters as removable chips: label, color, and the choice that removes it.
    fn chips(&self) -> Vec<(SharedString, Option<u32>, Option<Choice>)> {
        let library = self.app.library();
        let filter = &self.browse.filter;
        let mut chips = Vec::new();
        if self.browse.similar.is_some() {
            chips.push(("Similar colors".into(), None, None));
        }
        for color in &filter.colors {
            chips.push((color.to_hex().into(), Some(color.to_u32()), Some(Choice::FilterColor(color.to_u32()))));
        }
        for tag in &filter.tag_ids {
            if let Some(tag) = library.tag(*tag) {
                chips.push((format!("Tag: {}", tag.name).into(), None, Some(Choice::FilterTag(tag.id))));
            }
        }
        for folder in &filter.folder_ids {
            chips.push((
                format!("Folder: {}", library.folder_path(*folder)).into(),
                None,
                Some(Choice::FilterFolder(*folder)),
            ));
        }
        for kind in &filter.formats {
            chips.push((kind.label().into(), None, Some(Choice::FilterFormat(*kind))));
        }
        for shape in &filter.shapes {
            chips.push((shape.label().into(), None, Some(Choice::FilterShape(*shape))));
        }
        for (field, name) in &self.range_names.names {
            chips.push((
                format!("{}: {name}", field.title()).into(),
                None,
                Some(Choice::FilterRange(RangeChoice { field: *field, range: None })),
            ));
        }
        for (presence, title, wrap) in [
            (filter.note, "note", Choice::FilterNote as fn(Option<Presence>) -> Choice),
            (filter.link, "link", Choice::FilterLink),
        ] {
            if let Some(presence) = presence {
                let text = if presence == Presence::Has { format!("Has a {title}") } else { format!("No {title}") };
                chips.push((text.into(), None, Some(wrap(None))));
            }
        }
        chips
    }

    pub(crate) fn render_filter_bar(&mut self, metrics: &Metrics, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let buttons = Category::ALL.into_iter().enumerate().map(|(index, category)| {
            div()
                .id(("filter", index))
                .h(px(24.0))
                .flex_none()
                .flex()
                .items_center()
                .px(px(8.0))
                .rounded(tokens.control_radius)
                .hover(|style| style.bg(tokens.hover))
                .text_color(tokens.muted)
                .aria_label(category.title())
                .child(category.title())
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    this.open_checklist(event.position(), move |this| this.category_entries(category), cx);
                }))
                .test_support()
        });
        let chips = self.chips();
        let narrowed = self.browse.is_narrowed();
        let chips = chips.into_iter().enumerate().map(|(index, (label, color, choice))| {
            widgets::chip(("chip", index), label, cx)
                .when_some(color, |chip, color| {
                    chip.child(
                        div().size(px(10.0)).rounded_full().border_1().border_color(tokens.border).bg(rgb(color)),
                    )
                })
                .child(icon("x", 11.0).text_color(tokens.muted))
                .on_click(cx.listener(move |this, _, _, cx| match choice.clone() {
                    Some(choice) => this.choose_filter(choice, cx),
                    None => {
                        this.browse.similar = None;
                        this.changed(cx);
                    }
                }))
                .test_support()
        });

        div()
            .id("filter-bar")
            .w(px(metrics.content.width))
            .h(px(FILTER_BAR_HEIGHT))
            .flex()
            .items_center()
            .gap(px(2.0))
            .px(px(12.0))
            .overflow_x_scroll()
            .children(chips)
            .when(narrowed, |bar| {
                bar.child(
                    div()
                        .id("clear-filters")
                        .flex_none()
                        .px(px(8.0))
                        .text_color(tokens.accent)
                        .aria_label("Clear all")
                        .child("Clear all")
                        .on_click(cx.listener(|this, _, window, cx| this.clear_filters(window, cx)))
                        .test_support(),
                )
            })
            .child(ColorPicker::new(&self.color_picker).icon(icon("pipette", 13.0)).accessibility_label("Pick a color"))
            .children(buttons)
            .into_any_element()
    }
}
