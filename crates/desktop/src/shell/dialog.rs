//! Questions that need an answer before acting, and the keyboard shortcut list.

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Window,
    base::TestSupportExt,
    component::input::{Input, InputEvent, InputState},
    deferred, div,
    prelude::FluentBuilder,
    px, rgba,
};
use hyve_core::{
    FolderId, ItemId, TagId, View,
    shortcuts::{Command, display},
};
use hyve_ui::{Tokens, widgets};

use crate::{Hyve, search::browse::Page};

#[derive(Clone, Debug)]
pub(crate) enum Action {
    NewFolder { parent: Option<FolderId>, items: Vec<ItemId> },
    RenameFolder(FolderId),
    RenameTag(TagId),
    NewTag,
    RenameItem(ItemId),
    TagItems(Vec<ItemId>),
    DeleteFolder(FolderId),
    DeleteTag(TagId),
    DeleteForever(Vec<ItemId>),
    Shortcuts,
}

pub(crate) struct Dialog {
    title: SharedString,
    detail: SharedString,
    confirm: SharedString,
    danger: bool,
    input: Option<Entity<InputState>>,
    action: Action,
    _subscription: Option<Subscription>,
}

impl Hyve {
    fn prompt(
        &mut self,
        title: &str,
        value: String,
        confirm: &str,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
        let subscription = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.confirm_dialog(window, cx);
            }
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.menu = None;
        self.dialog = Some(Dialog {
            title: title.to_string().into(),
            detail: SharedString::default(),
            confirm: confirm.to_string().into(),
            danger: false,
            input: Some(input),
            action,
            _subscription: Some(subscription),
        });
        cx.notify();
    }

    fn confirm(
        &mut self,
        title: String,
        detail: &str,
        confirm: &str,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.menu = None;
        self.dialog = Some(Dialog {
            title: title.into(),
            detail: detail.to_string().into(),
            confirm: confirm.to_string().into(),
            danger: true,
            input: None,
            action,
            _subscription: None,
        });
        cx.notify();
    }

    pub(crate) fn ask_new_folder(
        &mut self,
        parent: Option<FolderId>,
        items: Vec<ItemId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = match parent.and_then(|id| self.app.library().folder(id)) {
            Some(folder) => format!("New folder in {}", folder.name),
            None => "New folder".into(),
        };
        self.prompt(&title, String::new(), "Create", Action::NewFolder { parent, items }, window, cx);
    }

    pub(crate) fn ask_new_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt("New tag", String::new(), "Create", Action::NewTag, window, cx);
    }

    pub(crate) fn ask_rename_folder(&mut self, id: FolderId, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.app.library().folder(id).map(|folder| folder.name.clone()).unwrap_or_default();
        self.prompt("Rename folder", name, "Rename", Action::RenameFolder(id), window, cx);
    }

    pub(crate) fn ask_rename_tag(&mut self, id: TagId, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.app.library().tag(id).map(|tag| tag.name.clone()).unwrap_or_default();
        self.prompt("Rename tag", name, "Rename", Action::RenameTag(id), window, cx);
    }

    pub(crate) fn ask_rename_item(&mut self, id: ItemId, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.app.item(id).map(|item| item.name.clone()).unwrap_or_default();
        self.prompt("Rename", name, "Rename", Action::RenameItem(id), window, cx);
    }

    pub(crate) fn ask_tag(&mut self, items: Vec<ItemId>, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt("Add tag", String::new(), "Add", Action::TagItems(items), window, cx);
    }

    pub(crate) fn ask_delete_folder(&mut self, id: FolderId, window: &mut Window, cx: &mut Context<Self>) {
        let title = format!("Delete the folder {}?", self.app.library().folder_path(id));
        self.confirm(
            title,
            "Its items stay in the library. Subfolders are deleted too.",
            "Delete folder",
            Action::DeleteFolder(id),
            window,
            cx,
        );
    }

    pub(crate) fn ask_delete_tag(&mut self, id: TagId, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.app.library().tag(id).map(|tag| tag.name.clone()).unwrap_or_default();
        self.confirm(
            format!("Delete the tag {name}?"),
            "Items keep everything else.",
            "Delete tag",
            Action::DeleteTag(id),
            window,
            cx,
        );
    }

    pub(crate) fn ask_delete_forever(&mut self, ids: Vec<ItemId>, window: &mut Window, cx: &mut Context<Self>) {
        let title = if ids.len() == 1 {
            "Delete this item forever?".into()
        } else {
            format!("Delete {} items forever?", ids.len())
        };
        self.confirm(title, "This cannot be undone.", "Delete forever", Action::DeleteForever(ids), window, cx);
    }

    pub(crate) fn ask_empty_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<ItemId> =
            self.app.library().items.values().filter(|item| item.is_trashed()).map(|item| item.id).collect();
        if !ids.is_empty() {
            self.ask_delete_forever(ids, window, cx);
        }
    }

    pub(crate) fn show_shortcuts(&mut self, cx: &mut Context<Self>) {
        self.dialog = Some(Dialog {
            title: "Keyboard shortcuts".into(),
            detail: SharedString::default(),
            confirm: "Close".into(),
            danger: false,
            input: None,
            action: Action::Shortcuts,
            _subscription: None,
        });
        cx.notify();
    }

    pub(crate) fn confirm_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &self.dialog else { return };
        let value = dialog.input.as_ref().map(|input| input.read(cx).value().trim().to_string()).unwrap_or_default();
        // An empty name keeps the dialog open.
        if dialog.input.is_some() && value.is_empty() {
            return;
        }
        let action = dialog.action.clone();
        self.dialog = None;
        window.focus(&self.focus, cx);
        match action {
            Action::NewFolder { parent, items } => match self.app.create_folder(&value, parent) {
                Ok((folder, change)) => {
                    self.apply(Ok(change), cx);
                    if !items.is_empty() {
                        let result = self.app.add_to_folder(&items, folder);
                        self.apply(result, cx);
                    }
                }
                Err(error) => self.failed(&error, cx),
            },
            Action::RenameFolder(id) => {
                let result = self.app.rename_folder(id, &value);
                self.apply(result, cx);
            }
            Action::RenameTag(id) => {
                let result = self.app.rename_tag(id, &value);
                self.apply(result, cx);
            }
            Action::NewTag => {
                let result = self.app.add_tag(&[], &value).map(|mut change| {
                    change.label = "Tag created".into();
                    change
                });
                self.apply(result, cx);
            }
            Action::RenameItem(id) => {
                let result = self.app.rename(id, &value);
                self.apply(result, cx);
            }
            Action::TagItems(items) => {
                let result = self.app.add_tag(&items, &value);
                self.apply(result, cx);
            }
            Action::DeleteFolder(id) => {
                let viewing = matches!(self.browse.view(), Some(View::Folder(open))
                    if open == id || self.app.library().subfolder_ids(id).contains(&open));
                let result = self.app.delete_folder(id);
                self.apply(result, cx);
                if viewing {
                    self.go(Page::Folders, cx);
                }
            }
            Action::DeleteTag(id) => {
                let result = self.app.delete_tag(id);
                self.apply(result, cx);
                if self.browse.view() == Some(View::Tag(id)) {
                    self.go(Page::Items(View::All), cx);
                }
            }
            Action::DeleteForever(ids) => {
                match self.app.delete_forever(&ids) {
                    Ok(number) => self.say(format!("Deleted {number} forever"), false, cx),
                    Err(error) => self.failed(&error, cx),
                }
                self.preview = None;
                self.changed(cx);
            }
            Action::Shortcuts => cx.notify(),
        }
    }

    fn shortcut_list(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let overrides = &self.app.settings().shortcuts;
        let mut section = "";
        let mut rows = Vec::new();
        for command in Command::ALL {
            if command.section() != section {
                section = command.section();
                rows.push(widgets::heading(section, cx).mt(px(6.0)).into_any_element());
            }
            let key = command.key(overrides).map(display).unwrap_or_else(|| "—".into());
            rows.push(
                div()
                    .flex()
                    .flex_none()
                    .justify_between()
                    .px(px(8.0))
                    .h(px(22.0))
                    .items_center()
                    .child(command.label())
                    .child(div().text_color(tokens.muted).child(key))
                    .into_any_element(),
            );
        }
        div()
            .id("shortcut-list")
            .flex()
            .flex_col()
            .max_h(px(420.0))
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    pub(crate) fn render_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        let tokens = Tokens::get(cx);
        let size = window.viewport_size();
        let list = matches!(dialog.action, Action::Shortcuts).then(|| self.shortcut_list(cx));
        let danger = dialog.danger;
        let panel = div()
            .id("dialog")
            .occlude()
            .w(px(if list.is_some() { 420.0 } else { 360.0 }))
            .max_h(size.height - px(96.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(16.0))
            .rounded(tokens.panel_radius)
            .bg(tokens.surface)
            .border_1()
            .border_color(tokens.border)
            .shadow_xl()
            .text_color(tokens.foreground)
            .aria_label(dialog.title.clone())
            .child(div().text_size(px(15.0)).child(dialog.title.clone()))
            .when(!dialog.detail.is_empty(), |panel| {
                panel.child(div().text_color(tokens.muted).child(dialog.detail.clone()))
            })
            .when_some(dialog.input.as_ref(), |panel, input| panel.child(Input::new(input)))
            .children(list)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .when(!matches!(dialog.action, Action::Shortcuts), |buttons| {
                        buttons.child(
                            widgets::button("dialog-cancel", "Cancel", false, cx)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.dialog = None;
                                    window.focus(&this.focus, cx);
                                    cx.notify();
                                }))
                                .test_support(),
                        )
                    })
                    .child(
                        widgets::button("dialog-confirm", dialog.confirm.clone(), !danger, cx)
                            .when(danger, |button| {
                                button.bg(tokens.danger).border_color(tokens.danger).text_color(gpui_kit::white())
                            })
                            .on_click(cx.listener(|this, _, window, cx| this.confirm_dialog(window, cx)))
                            .test_support(),
                    ),
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .test_support();
        Some(
            deferred(widgets::fade_in(
                "dialog-in",
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(size.width)
                    .h(size.height)
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0x00000066))
                    // Keeps the window buttons usable above the dimmed layer.
                    .child(div().absolute().left_0().right_0().bottom_0().top(px(44.0)).occlude())
                    .child(panel),
                self.gallery.animate,
            ))
            .with_priority(1)
            .into_any_element(),
        )
    }
}
