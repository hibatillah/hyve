//! The shortcut list: search, change a key, and reset. A clash names the other action.

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window,
    base::TestSupportExt,
    component::input::{Input, InputEvent, InputState},
    div,
    prelude::FluentBuilder,
    px,
};
use hyve_core::shortcuts::{Command, conflict, display, normalize};
use hyve_ui::{Tokens, widgets};

use crate::Hyve;

pub(crate) struct ShortcutsState {
    search: Entity<InputState>,
    /// Waiting for the new key of this command.
    recording: Option<Command>,
    message: Option<String>,
    _subscription: Subscription,
}

impl ShortcutsState {
    pub fn new(window: &mut Window, cx: &mut Context<Hyve>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search shortcuts"));
        let subscription = cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self { search, recording: None, message: None, _subscription: subscription }
    }

    pub fn stop(&mut self) {
        self.recording = None;
        self.message = None;
    }
}

impl Hyve {
    /// While recording, the next key becomes the shortcut. Returns true when the key was taken.
    pub(crate) fn record_shortcut(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(command) = self.settings_panel.as_ref().and_then(|panel| panel.shortcuts.recording) else {
            return false;
        };
        if key == "escape" && command != Command::Cancel {
            if let Some(panel) = &mut self.settings_panel {
                panel.shortcuts.stop();
            }
            cx.notify();
            return true;
        }
        self.set_shortcut(command, &normalize(key), cx);
        window.focus(&self.focus, cx);
        true
    }

    /// Gives `command` a key unless another action already uses it there.
    pub fn set_shortcut(&mut self, command: Command, key: &str, cx: &mut Context<Self>) {
        let other = conflict(command, key, &self.app.settings().shortcuts);
        let message = match other {
            Some(other) if !key.is_empty() => Some(format!("{} is already used by {}.", display(key), other.label())),
            _ => {
                let key = key.to_string();
                self.save(cx, |settings| {
                    if key == command.default_key() {
                        settings.shortcuts.remove(command.id());
                    } else {
                        settings.shortcuts.insert(command.id().to_string(), key);
                    }
                });
                None
            }
        };
        if let Some(panel) = &mut self.settings_panel {
            panel.shortcuts.recording = None;
            panel.shortcuts.message = message;
        }
        cx.notify();
    }

    /// The last message about a clash, for tests.
    pub fn shortcut_message(&self) -> Option<&str> {
        self.settings_panel.as_ref()?.shortcuts.message.as_deref()
    }

    pub(super) fn shortcuts_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let Some(panel) = &self.settings_panel else { return div().into_any_element() };
        let state = &panel.shortcuts;
        let search = state.search.clone();
        let recording = state.recording;
        let message = state.message.clone();
        let wanted = search.read(cx).value().trim().to_lowercase();
        let overrides = self.app.settings().shortcuts.clone();

        let mut section = "";
        let mut rows = Vec::new();
        for (index, command) in Command::ALL.iter().copied().enumerate() {
            let key = command.key(&overrides).map(display).unwrap_or_else(|| "None".into());
            let matches = wanted.is_empty()
                || command.label().to_lowercase().contains(&wanted)
                || command.section().to_lowercase().contains(&wanted)
                || key.to_lowercase().contains(&wanted);
            if !matches {
                continue;
            }
            if command.section() != section {
                section = command.section();
                rows.push(widgets::heading(section, cx).mt(px(8.0)).into_any_element());
            }
            let changed = overrides.contains_key(command.id());
            let waiting = recording == Some(command);
            rows.push(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(30.0))
                    .px(px(8.0))
                    .child(div().flex_1().min_w_0().truncate().child(command.label()))
                    .when(changed, |row| {
                        row.child(
                            div()
                                .id(("reset-shortcut", index))
                                .text_color(tokens.accent)
                                .text_size(px(hyve_ui::size::TEXT_SMALL))
                                .aria_label(format!("Reset {}", command.label()))
                                .child("Reset")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_shortcut(command, command.default_key(), cx)
                                }))
                                .test_support(),
                        )
                    })
                    .child(
                        div()
                            .id(("shortcut", index))
                            .w(px(150.0))
                            .h(px(24.0))
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .rounded(tokens.control_radius)
                            .border_1()
                            .border_color(if waiting { tokens.accent } else { tokens.border })
                            .hover(|style| style.bg(tokens.hover))
                            .aria_label(format!("Change {}", command.label()))
                            .child(if waiting { "Press keys…".to_string() } else { key })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                window.focus(&this.focus, cx);
                                if let Some(panel) = &mut this.settings_panel {
                                    panel.shortcuts.recording = Some(command);
                                    panel.shortcuts.message = None;
                                    cx.notify();
                                }
                            }))
                            .test_support(),
                    )
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .child(
                div().flex().gap(px(8.0)).child(div().flex_1().child(Input::new(&search))).child(
                    widgets::button("reset-shortcuts", "Reset all", false, cx)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save(cx, |settings| settings.shortcuts.clear());
                            if let Some(panel) = &mut this.settings_panel {
                                panel.shortcuts.stop();
                            }
                            cx.notify();
                        }))
                        .test_support(),
                ),
            )
            .when_some(message, |page, message| page.child(div().py(px(6.0)).text_color(tokens.danger).child(message)))
            .children(rows)
            .into_any_element()
    }
}
