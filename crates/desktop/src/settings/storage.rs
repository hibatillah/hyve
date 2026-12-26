//! Cloud storage: connecting, moving to another one, how much is here, the cache limit, and backups.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use gpui_kit::{
    AnyElement, AppContext, Context, Div, Entity, IntoElement, ParentElement, Stateful, StatefulInteractiveElement,
    Styled, Window,
    base::TestSupportExt,
    component::input::{Input, InputState},
    div,
    prelude::FluentBuilder,
    px,
};
use hyve_app::{App, R2Config, Usage};
use hyve_ui::{Tokens, format, widgets};

use super::{Row, Section};
use crate::Hyve;

const LABELS: [&str; 6] = ["Endpoint", "Region", "Bucket", "Access key ID", "Secret access key", "Folder in bucket"];

type Form = [Entity<InputState>; 6];

/// A long job on the storage, shown as a count while it runs.
pub(crate) struct Transfer {
    label: &'static str,
    done: Arc<AtomicUsize>,
    total: usize,
}

/// A step that waits for a second click.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Question {
    /// This many files would no longer be available.
    Disconnect(usize),
    DeleteOld,
}

pub(crate) struct StorageState {
    inputs: Form,
    /// The details of the storage to move to, while that form is open.
    move_inputs: Option<Form>,
    question: Option<Question>,
    busy: bool,
    message: Option<String>,
    /// Worked out when the page opens; counting files is not free.
    usage: Option<Usage>,
}

/// `config` fills the fields; the secret is never put back on screen.
fn form(config: Option<&R2Config>, window: &mut Window, cx: &mut Context<Hyve>) -> Form {
    let values = match config {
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
    values.map(|value| {
        let secret = index == 4;
        let placeholder =
            if secret && config.is_some() { "Saved in Windows Credential Manager" } else { LABELS[index] };
        index += 1;
        cx.new(|cx| InputState::new(window, cx).default_value(value).placeholder(placeholder).masked(secret))
    })
}

fn read(form: &Form, cx: &Context<Hyve>) -> R2Config {
    let value = |index: usize| form[index].read(cx).value().trim().to_string();
    R2Config {
        endpoint: value(0),
        region: value(1),
        bucket: value(2),
        access_key_id: value(3),
        secret_access_key: value(4),
        prefix: value(5),
    }
}

impl StorageState {
    pub fn new(app: &App, window: &mut Window, cx: &mut Context<Hyve>) -> Self {
        let config = app.r2_config().ok().flatten();
        Self {
            inputs: form(config.as_ref(), window, cx),
            move_inputs: None,
            question: None,
            busy: false,
            message: None,
            usage: app.usage().ok(),
        }
    }
}

fn fields(form: &Form, locked: bool, tokens: &Tokens) -> Div {
    div().flex().flex_col().gap(px(6.0)).children(form.iter().zip(LABELS).map(|(input, label)| {
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(div().w(px(120.0)).flex_none().text_color(tokens.muted).child(label))
            .child(div().flex_1().child(Input::new(input).disabled(locked)))
    }))
}

/// A button that does `act`, or a greyed one when it cannot be used now.
fn action(
    id: &'static str,
    text: &'static str,
    primary: bool,
    enabled: bool,
    act: fn(&mut Hyve, &mut Window, &mut Context<Hyve>),
    cx: &mut Context<Hyve>,
) -> Stateful<Div> {
    widgets::button(id, text, primary, cx).when(!enabled, |button| button.opacity(0.5)).when(enabled, |button| {
        button.on_click(cx.listener(move |this, _, window, cx| {
            act(this, window, cx);
            cx.notify();
        }))
    })
}

impl Hyve {
    fn connect_storage(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = &self.settings_panel else { return };
        let config = read(&panel.storage.inputs, cx);
        if !config.is_complete() {
            return self.storage_message("Fill in every field.", false, cx);
        }
        self.storage_message("Testing the connection…", true, cx);
        let checked = config.clone();
        let check = cx.background_spawn(async move { hyve_app::check_r2(&checked).map(drop) });
        cx.spawn(async move |this, cx| {
            let result = check.await;
            let _ = this.update(cx, |this, cx| {
                match result.and_then(|()| this.app.connect_r2(&config)) {
                    Ok(()) => this.storage_message("Your files are being sent to the storage.", false, cx),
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

    /// Runs `job` off the UI thread and shows its count; it goes on when Settings is closed.
    fn transfer<T: Send + 'static>(
        &mut self,
        label: &'static str,
        total: usize,
        job: impl FnOnce(&AtomicUsize) -> anyhow::Result<T> + Send + 'static,
        then: impl FnOnce(&mut Hyve, anyhow::Result<T>, &mut Context<Hyve>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let done = Arc::new(AtomicUsize::new(0));
        self.transfer = Some(Transfer { label, done: done.clone(), total });
        if let Some(panel) = &mut self.settings_panel {
            panel.storage.message = None;
            panel.storage.question = None;
        }
        let work = cx.background_spawn(async move { job(&done) });
        cx.spawn(async move |this, cx| {
            while this.update(cx, |this, cx| this.transfer.as_ref().map(|_| cx.notify()).is_some()).unwrap_or(false) {
                cx.background_executor().timer(Duration::from_millis(300)).await;
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.transfer = None;
                then(this, result, cx);
                if let Some(panel) = &mut this.settings_panel {
                    panel.storage.usage = this.app.usage().ok();
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Tells the outcome on the page, or in a message when the page is closed.
    fn storage_outcome(&mut self, message: String, cx: &mut Context<Self>) {
        if self.settings_panel.is_some() {
            self.storage_message(&message, false, cx);
        } else {
            self.say(message, false, cx);
        }
    }

    fn move_storage(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.settings_panel.as_ref().and_then(|panel| panel.storage.move_inputs.as_ref()) else {
            return;
        };
        let config = read(form, cx);
        if !config.is_complete() {
            return self.storage_message("Fill in every field.", false, cx);
        }
        self.copy_to(config, Vec::new(), cx);
    }

    /// Copies until the new storage holds everything, then switches. Items added meanwhile get another round.
    fn copy_to(&mut self, config: R2Config, copied: Vec<String>, cx: &mut Context<Self>) {
        let plan = match self.app.plan_move(&config, &copied) {
            Ok(plan) => plan,
            Err(error) => return self.storage_outcome(format!("Could not move: {error:#}"), cx),
        };
        let total = plan.total();
        self.transfer(
            "Copying to the new storage",
            total,
            move |done| plan.run(done),
            move |this, result, cx| {
                let finished = result.and_then(|more| {
                    let all: Vec<String> = copied.into_iter().chain(more).collect();
                    Ok((this.app.finish_move(&config, &all)?, all))
                });
                match finished {
                    Ok((true, _)) => {
                        if let Some(panel) = &mut this.settings_panel {
                            panel.storage.move_inputs = None;
                        }
                        this.gallery.thumbnails.retry_failed();
                        this.storage_outcome("Moved. The old storage still has its files.".into(), cx);
                    }
                    Ok((false, all)) => this.copy_to(config, all, cx),
                    Err(error) => {
                        this.storage_outcome(format!("Not moved, the old storage is still in use: {error:#}"), cx)
                    }
                }
            },
            cx,
        );
    }

    fn ask_to_disconnect(&mut self, cx: &mut Context<Self>) {
        match self.app.cloud_only().total() {
            0 => self.disconnect_storage(cx),
            count => self.ask(Some(Question::Disconnect(count))),
        }
    }

    fn ask(&mut self, question: Option<Question>) {
        if let Some(panel) = &mut self.settings_panel {
            panel.storage.question = question;
        }
    }

    fn disconnect_storage(&mut self, cx: &mut Context<Self>) {
        self.ask(None);
        match self.app.disconnect_r2() {
            Ok(()) => self.storage_outcome("Disconnected. Nothing was deleted from the storage.".into(), cx),
            Err(error) => self.failed(&error, cx),
        }
    }

    fn download_then_disconnect(&mut self, cx: &mut Context<Self>) {
        let download = self.app.cloud_only();
        let total = download.total();
        self.transfer(
            "Downloading",
            total,
            move |done| download.run(done),
            |this, result, cx| match result {
                Ok(()) => this.disconnect_storage(cx),
                Err(error) => this.storage_outcome(format!("Still connected, a download failed: {error:#}"), cx),
            },
            cx,
        );
    }

    fn delete_old_files(&mut self, cx: &mut Context<Self>) {
        let job = match self.app.plan_delete_old() {
            Ok(job) => job,
            Err(error) => return self.storage_outcome(format!("{error:#}"), cx),
        };
        let total = job.total();
        self.transfer(
            "Deleting the old files",
            total,
            move |done| job.run(done),
            |this, result, cx| match result.and_then(|()| this.app.forget_old_storage()) {
                Ok(()) => this.storage_outcome("The files in the old storage are deleted.".into(), cx),
                Err(error) => this.storage_outcome(format!("Not all old files were deleted: {error:#}"), cx),
            },
            cx,
        );
    }

    pub(super) fn storage_page(&mut self, cx: &mut Context<Self>) -> Vec<Section> {
        let tokens = Tokens::get(cx);
        let status = self.app.sync_status();
        let limit = self.app.settings().cache_limit_megabytes;
        let last_backup = self.app.last_backup_at().map(format::date).unwrap_or_else(|| "Never".into());
        let config = self.app.r2_config().ok().flatten();
        let old = self.app.old_storage().ok().flatten();
        let progress = self.transfer.as_ref().map(|transfer| {
            format!("{}: {} of {}", transfer.label, transfer.done.load(Ordering::Relaxed), transfer.total)
        });
        let Some(panel) = &self.settings_panel else { return Vec::new() };
        let state = &panel.storage;
        let (busy, message, usage, question) = (state.busy, state.message.clone(), state.usage, state.question);
        let (inputs, move_inputs) = (state.inputs.clone(), state.move_inputs.clone());
        let connected = status.connected;
        let free = !busy && progress.is_none();

        let small = |text: String| div().text_size(px(hyve_ui::size::TEXT_SMALL)).text_color(tokens.muted).child(text);
        let buttons = || div().flex().flex_wrap().gap(px(8.0));

        let (state_name, state_color) = if !connected {
            ("Not connected", tokens.muted)
        } else if status.last_error.is_some() {
            ("Problem", tokens.danger)
        } else if status.working || progress.is_some() {
            ("Synchronizing", tokens.accent)
        } else {
            ("Connected", tokens.accent)
        };
        let pill = div()
            .flex_none()
            .px(px(10.0))
            .py(px(2.0))
            .rounded_full()
            .border_1()
            .border_color(state_color)
            .when(connected && status.last_error.is_none(), |pill| pill.bg(tokens.accent_soft))
            .text_color(state_color)
            .child(state_name);
        let detail = match (&config, &status.last_error) {
            (_, Some(error)) => format!("The last synchronization failed: {error}"),
            (Some(config), _) if connected => format!("Bucket {}, folder {}", config.bucket, config.prefix),
            _ => "Any service with an S3-compatible API. Files stay on this computer until you connect.".into(),
        };

        let connect = if connected {
            action("r2-connect", "Connected", false, false, |_, _, _| {}, cx)
        } else {
            let text = if busy { "Testing…" } else { "Connect" };
            action("r2-connect", text, true, free, |this, _, cx| this.connect_storage(cx), cx)
        };
        let mut main = buttons().child(connect.test_support());
        if connected {
            main = main
                .child(
                    action("r2-sync", "Synchronize", false, free, |this, _, _| this.app.sync_now(), cx).test_support(),
                )
                .child(
                    action("r2-disconnect", "Disconnect", false, free, |this, _, cx| this.ask_to_disconnect(cx), cx)
                        .test_support(),
                );
        }
        let mut connection = vec![
            Row::new("Cloud storage", pill).detail(detail).keywords("s3 r2 connect disconnect synchronize sync"),
            Row::content(div().flex().flex_col().gap(px(10.0)).child(fields(&inputs, connected, &tokens)).child(main)),
        ];
        if let Some(Question::Disconnect(count)) = question {
            let text = format!("{count} files are only in the storage. Download them first to keep them available.");
            let answers = buttons()
                .child(
                    action(
                        "r2-download",
                        "Download and disconnect",
                        true,
                        free,
                        |this, _, cx| this.download_then_disconnect(cx),
                        cx,
                    )
                    .test_support(),
                )
                .child(
                    action(
                        "r2-disconnect-now",
                        "Disconnect anyway",
                        false,
                        free,
                        |this, _, cx| this.disconnect_storage(cx),
                        cx,
                    )
                    .test_support(),
                )
                .child(action("r2-cancel", "Cancel", false, true, |this, _, _| this.ask(None), cx).test_support());
            connection.push(Row::content(div().flex().flex_col().gap(px(8.0)).child(text).child(answers)));
        }
        connection.extend(progress.clone().map(|progress| Row::content(div().child(progress))));
        connection.extend(message.map(|message| Row::content(small(message))));
        let mut sections = vec![Section::new("Connection", connection)];

        if let Some(old) = &old {
            let deleting = question == Some(Question::DeleteOld);
            let delete = if deleting {
                action(
                    "r2-delete-old-now",
                    "Delete them for good",
                    true,
                    free,
                    |this, _, cx| this.delete_old_files(cx),
                    cx,
                )
            } else {
                action(
                    "r2-delete-old",
                    "Delete old files",
                    false,
                    free && connected,
                    |this, _, _| this.ask(Some(Question::DeleteOld)),
                    cx,
                )
            };
            let keep = action(
                "r2-keep-old",
                "Keep them",
                false,
                free,
                |this, _, cx| {
                    this.ask(None);
                    if let Err(error) = this.app.forget_old_storage() {
                        this.failed(&error, cx);
                    }
                },
                cx,
            );
            sections.push(Section::new(
                "Old storage",
                vec![
                    Row::new(
                        "Files left after the move",
                        buttons().child(delete.test_support()).child(keep.test_support()),
                    )
                    .detail(format!(
                        "Bucket {}, folder {}. Nothing there is deleted unless you choose it.",
                        old.bucket, old.prefix
                    )),
                ],
            ));
        } else if connected {
            let mut rows = Vec::new();
            match &move_inputs {
                None => {
                    let open = action(
                        "r2-move",
                        "Move…",
                        false,
                        free,
                        |this, window, cx| {
                            let inputs = form(None, window, cx);
                            if let Some(panel) = &mut this.settings_panel {
                                panel.storage.move_inputs = Some(inputs);
                            }
                        },
                        cx,
                    );
                    rows.push(
                        Row::new("Move to another storage", open.test_support())
                            .detail("Copies and checks every file, then switches. The old files stay."),
                    );
                }
                Some(inputs) => {
                    let start =
                        action("r2-move-start", "Test and copy", true, free, |this, _, cx| this.move_storage(cx), cx);
                    let cancel = action(
                        "r2-move-cancel",
                        "Cancel",
                        false,
                        free,
                        |this, _, _| {
                            if let Some(panel) = &mut this.settings_panel {
                                panel.storage.move_inputs = None;
                            }
                        },
                        cx,
                    );
                    rows.push(Row::new("Move to another storage", div()).detail("Enter the new storage."));
                    rows.push(Row::content(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .child(fields(inputs, !free, &tokens))
                            .child(buttons().child(start.test_support()).child(cancel.test_support())),
                    ));
                }
            }
            sections.push(Section::new("Move", rows));
        }

        let mut copies = Vec::new();
        if let Some(usage) = usage {
            let amount = format!(
                "{} files, {}, {} waiting to synchronize",
                usage.files,
                format::size(usage.bytes),
                usage.pending_uploads
            );
            copies.push(
                Row::new("Files here", div().flex_none().child(amount))
                    .detail("A file that is not in the storage yet is never removed from this computer."),
            );
        }
        let limits = self.choices(
            "cache-limit",
            limit,
            &[("1 GB", 1024), ("2 GB", 2048), ("5 GB", 5120), ("10 GB", 10240)],
            |this, value, _, cx| this.save(cx, |settings| settings.cache_limit_megabytes = value),
            cx,
        );
        copies.push(
            Row::new("Space for copies", limits)
                .detail("Above this, the oldest files already in the storage are removed from this computer.")
                .keywords("cache limit"),
        );
        let backup: AnyElement = widgets::button("backup-now", "Back up now", false, cx)
            .on_click(cx.listener(|this, _, _, cx| match this.app.back_up() {
                Ok(_) => this.say("Database backed up", false, cx),
                Err(error) => this.failed(&error, cx),
            }))
            .test_support()
            .into_any_element();
        let backup = div().flex().flex_none().items_center().gap(px(10.0)).child(small(last_backup)).child(backup);
        sections.push(Section::new("This computer", copies));
        sections.push(Section::new(
            "Backup",
            vec![Row::new("Database backup", backup).detail("Made daily, and copied to the storage when connected.")],
        ));
        sections
    }
}
