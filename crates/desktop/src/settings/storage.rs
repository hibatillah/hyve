//! R2 connection, how much is stored, the cache limit, and database backups.

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window,
    base::TestSupportExt,
    component::input::{Input, InputState},
    div,
    prelude::FluentBuilder,
    px,
};
use hyve_app::{App, R2Config, Usage};
use hyve_ui::{Tokens, format, widgets};

use super::field;
use crate::Hyve;

const LABELS: [&str; 6] = ["Endpoint", "Region", "Bucket", "Access key ID", "Secret access key", "Folder in bucket"];

pub(crate) struct StorageState {
    inputs: [Entity<InputState>; 6],
    busy: bool,
    message: Option<String>,
    /// Worked out when the page opens; counting files is not free.
    usage: Option<Usage>,
}

impl StorageState {
    pub fn new(app: &App, window: &mut Window, cx: &mut Context<Hyve>) -> Self {
        let config = app.r2_config().ok().flatten();
        let values = match &config {
            // The secret is never put back on screen.
            Some(config) => [
                config.endpoint.clone(),
                config.region.clone(),
                config.bucket.clone(),
                config.access_key_id.clone(),
                String::new(),
                config.prefix.clone(),
            ],
            None => [String::new(), "auto".into(), String::new(), String::new(), String::new(), "desktop/".into()],
        };
        let mut index = 0;
        let inputs = values.map(|value| {
            let secret = index == 4;
            let placeholder = if secret && config.is_some() { "Saved. Type to replace." } else { LABELS[index] };
            index += 1;
            cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(placeholder).masked(secret))
        });
        Self { inputs, busy: false, message: None, usage: app.usage().ok() }
    }
}

impl Hyve {
    fn connect_storage(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = &self.settings_panel else { return };
        let value = |index: usize| panel.storage.inputs[index].read(cx).value().trim().to_string();
        let mut secret = value(4);
        if secret.is_empty() {
            secret = self.app.r2_config().ok().flatten().map(|config| config.secret_access_key).unwrap_or_default();
        }
        let config = R2Config {
            endpoint: value(0),
            region: value(1),
            bucket: value(2),
            access_key_id: value(3),
            secret_access_key: secret,
            prefix: value(5),
        };
        if !config.is_complete() {
            return self.storage_message("Fill in every field.", false, cx);
        }
        self.storage_message("Checking…", true, cx);
        let checked = config.clone();
        let check = cx.background_spawn(async move { hyve_app::check_r2(&checked).map(drop) });
        cx.spawn(async move |this, cx| {
            let result = check.await;
            let _ = this.update(cx, |this, cx| {
                match result.and_then(|()| this.app.connect_r2(&config)) {
                    Ok(()) => this.storage_message("Connected. Files upload in the background.", false, cx),
                    Err(error) => this.storage_message(&format!("Could not connect: {error:#}"), false, cx),
                }
                this.gallery.thumbnails.retry_failed();
            });
        })
        .detach();
    }

    fn storage_message(&mut self, message: &str, busy: bool, cx: &mut Context<Self>) {
        if let Some(panel) = &mut self.settings_panel {
            panel.storage.message = Some(message.to_string());
            panel.storage.busy = busy;
            cx.notify();
        }
    }

    pub(super) fn storage_page(&mut self, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let status = self.app.sync_status();
        let limit = self.app.settings().cache_limit_megabytes;
        let last_backup = self.app.last_backup_at().map(format::date).unwrap_or_else(|| "Never".into());
        let Some(panel) = &self.settings_panel else { return div().into_any_element() };
        let state = &panel.storage;
        let (busy, message, usage) = (state.busy, state.message.clone(), state.usage);
        let inputs = state.inputs.clone();

        let state_line = if !status.connected {
            "Not connected. Files stay on this computer.".to_string()
        } else if let Some(error) = &status.last_error {
            format!("Connected, but the last upload failed: {error}")
        } else if status.working {
            "Connected. Uploading…".to_string()
        } else {
            "Connected.".to_string()
        };
        let form = div().flex().flex_col().gap(px(6.0)).children(inputs.iter().zip(LABELS).map(|(input, label)| {
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().w(px(120.0)).flex_none().text_color(tokens.muted).child(label))
                .child(div().flex_1().child(Input::new(input)))
        }));
        let buttons = div()
            .flex()
            .gap(px(8.0))
            .py(px(10.0))
            .child(
                widgets::button("r2-connect", if busy { "Connecting…" } else { "Connect" }, true, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.connect_storage(cx)))
                    .test_support(),
            )
            .when(status.connected, |buttons| {
                buttons
                    .child(
                        widgets::button("r2-sync", "Upload now", false, cx)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.sync_now();
                                cx.notify();
                            }))
                            .test_support(),
                    )
                    .child(
                        widgets::button("r2-disconnect", "Disconnect", false, cx)
                            .on_click(cx.listener(|this, _, _, cx| match this.app.disconnect_r2() {
                                Ok(()) => this.storage_message("Disconnected. Nothing was deleted from R2.", false, cx),
                                Err(error) => this.failed(&error, cx),
                            }))
                            .test_support(),
                    )
            });
        let limits = self.choices(
            "cache-limit",
            limit,
            &[("1 GB", 1024), ("2 GB", 2048), ("5 GB", 5120), ("10 GB", 10240)],
            |this, value, _, cx| this.save(cx, |settings| settings.cache_limit_megabytes = value),
            cx,
        );
        let backup = widgets::button("backup-now", "Back up now", false, cx)
            .on_click(cx.listener(|this, _, _, cx| match this.app.back_up() {
                Ok(_) => this.say("Database backed up", false, cx),
                Err(error) => this.failed(&error, cx),
            }))
            .test_support();

        div()
            .flex()
            .flex_col()
            .child(div().pb(px(8.0)).child("Cloudflare R2"))
            .child(
                div().pb(px(8.0)).text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(state_line),
            )
            .child(form)
            .child(buttons)
            .when_some(message, |page, message| {
                page.child(div().pb(px(8.0)).text_size(px(hyve_ui::size::TEXT_SMALL)).child(message))
            })
            .when_some(usage, |page, usage| {
                page.child(field(
                    "On this computer",
                    "Copies kept here. Files waiting for upload are never removed.",
                    div().flex_none().child(format!(
                        "{} files, {}, {} waiting",
                        usage.files,
                        format::size(usage.bytes),
                        usage.pending_uploads
                    )),
                    &tokens,
                ))
            })
            .child(field("Cache limit", "Applies to files already stored in R2.", limits, &tokens))
            .child(field("Database backup", "Made daily and uploaded when R2 is connected.", backup, &tokens).child(
                div().flex_none().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(last_backup),
            ))
            .into_any_element()
    }
}
