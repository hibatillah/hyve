//! Adding files by drop, paste, the + button, or Ctrl+O. Reading happens in the background;
//! a placeholder holds each file's spot until its item is ready.

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
};

use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyElement, ClipboardEntry, Context, ExternalPaths, ImageFormat, InteractiveElement, IntoElement, MouseMoveEvent,
    ParentElement, PathPromptOptions, PlatformInput, SharedString, Styled, Window, base::TestSupportExt, canvas, div,
    px,
};
use hyve_app::{Change, ImportDetails, PlannedFile, Prepared, plan_import};
use hyve_core::{Destination, ItemId, View};
use hyve_ui::{Tokens, icon};

use crate::{Hyve, gallery::Key};

/// Files read at the same time.
const AT_ONCE: usize = 3;

struct Waiting {
    pending: u64,
    batch: u64,
    file: PlannedFile,
}

struct Batch {
    destination: Destination,
    change: Change,
    added_ids: Vec<ItemId>,
    existing: usize,
    failed: Vec<String>,
    remaining: usize,
}

#[derive(Default)]
pub(crate) struct Imports {
    serial: u64,
    /// Placeholders on screen, newest first.
    pending: Vec<(u64, Destination)>,
    waiting: VecDeque<Waiting>,
    reading: usize,
    batches: HashMap<u64, Batch>,
}

impl Imports {
    fn next(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
}

/// GPUI ignores hover after a key press, and files dragged in from outside send no real mouse event.
/// Sending the drag position again as one makes drop targets work right after typing.
fn wake_pointer() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |_, _, window, _| {
            window.on_mouse_event(|event: &MouseMoveEvent, _, window, cx| {
                if cx.has_active_drag() && window.last_input_was_keyboard() {
                    let event = event.clone();
                    window.defer(cx, move |window, cx| {
                        window.dispatch_event(PlatformInput::MouseMove(event), cx);
                    });
                }
            });
        },
    )
    .absolute()
}

fn plural(number: usize) -> String {
    format!("{number} item{}", if number == 1 { "" } else { "s" })
}

impl Hyve {
    /// True while files are still being read.
    pub fn is_importing(&self) -> bool {
        !self.imports.batches.is_empty()
    }

    /// Placeholders that belong on the page being viewed.
    pub(crate) fn pending_keys(&self) -> Vec<Key> {
        if self.browse.is_narrowed() {
            return Vec::new();
        }
        let view = self.browse.view();
        self.imports
            .pending
            .iter()
            .filter(|(_, destination)| match view {
                Some(View::All) => true,
                Some(View::Inbox) => destination.folder_id.is_none(),
                Some(View::Folder(folder)) => destination.folder_id == Some(folder),
                Some(View::Tag(tag)) => destination.tag_id == Some(tag),
                _ => false,
            })
            .map(|(id, _)| Key::Pending(*id))
            .collect()
    }

    fn destination_name(&self, destination: Destination) -> String {
        let library = self.app.library();
        match destination {
            Destination { folder_id: Some(folder), .. } => library.folder_path(folder),
            Destination { tag_id: Some(tag), .. } => {
                library.tag(tag).map(|tag| format!("#{}", tag.name)).unwrap_or_else(|| "Inbox".into())
            }
            _ => "Inbox".into(),
        }
    }

    /// Adds files to the page being viewed.
    pub(crate) fn import_here(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        match self.browse.destination() {
            Ok(destination) => self.import_paths(paths, destination, window, cx),
            Err(_) => self.say("Items cannot be added to Trash", false, cx),
        }
    }

    pub fn import_paths(
        &mut self,
        paths: Vec<PathBuf>,
        destination: Destination,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let plan = cx.background_spawn(async move { plan_import(&paths) });
        let batch = self.imports.next();
        self.imports.batches.insert(
            batch,
            Batch {
                destination,
                change: Change::new("Added"),
                added_ids: Vec::new(),
                existing: 0,
                failed: Vec::new(),
                remaining: 0,
            },
        );
        cx.spawn(async move |this, cx| {
            let (files, rejected) = plan.await;
            let _ = this.update(cx, |this, cx| {
                let imports = &mut this.imports;
                let Some(entry) = imports.batches.get_mut(&batch) else { return };
                entry.remaining = files.len();
                entry.failed = rejected;
                for file in files {
                    let pending = imports.next();
                    imports.pending.push((pending, destination));
                    imports.waiting.push_back(Waiting { pending, batch, file });
                }
                this.finish_batch(batch, cx);
                this.pump_imports(cx);
                this.gallery.invalidate();
                cx.notify();
            });
        })
        .detach();
    }

    fn pump_imports(&mut self, cx: &mut Context<Self>) {
        while self.imports.reading < AT_ONCE {
            let Some(waiting) = self.imports.waiting.pop_front() else { return };
            self.imports.reading += 1;
            let importer = self.app.importer();
            let path = waiting.file.path.clone();
            let read = cx.background_spawn(async move { importer.prepare(&path) });
            cx.spawn(async move |this, cx| {
                let prepared = read.await;
                let _ = this.update(cx, |this, cx| this.imported(waiting, prepared, cx));
            })
            .detach();
        }
    }

    fn imported(&mut self, waiting: Waiting, prepared: anyhow::Result<Prepared>, cx: &mut Context<Self>) {
        self.imports.reading -= 1;
        self.imports.pending.retain(|(id, _)| *id != waiting.pending);
        if let Some(batch) = self.imports.batches.get_mut(&waiting.batch) {
            batch.remaining -= 1;
            let added = prepared.and_then(|prepared| {
                self.app.add(
                    &prepared,
                    batch.destination,
                    &waiting.file.folders,
                    &ImportDetails::default(),
                    &mut batch.change,
                )
            });
            match added {
                Ok(added) if added.is_new => batch.added_ids.push(added.id),
                Ok(_) => batch.existing += 1,
                Err(error) => {
                    log::warn!(target: "hyve", "could not add a file: {error:#}");
                    let name = waiting.file.path.file_name().map(|name| name.to_string_lossy().into_owned());
                    batch.failed.push(name.unwrap_or_default());
                }
            }
        }
        self.changed(cx);
        self.finish_batch(waiting.batch, cx);
        self.pump_imports(cx);
    }

    /// Records the batch for undo and says what happened once every file is done.
    fn finish_batch(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.imports.batches.get(&id).is_none_or(|batch| batch.remaining > 0) {
            return;
        }
        let Some(batch) = self.imports.batches.remove(&id) else { return };
        let place = self.destination_name(batch.destination);
        let mut parts = Vec::new();
        if !batch.added_ids.is_empty() {
            parts.push(format!("Added {} to {place}", plural(batch.added_ids.len())));
        }
        if batch.existing > 0 {
            parts.push(format!("{} already here", plural(batch.existing)));
        }
        match batch.failed.as_slice() {
            [] => {}
            [name] => parts.push(format!("Could not add {name}")),
            [name, rest @ ..] => parts.push(format!("Could not add {name} and {} more", rest.len())),
        }
        let undo = !batch.change.is_empty();
        self.app.commit(batch.change);
        // A filter can hide what was just added, so say where it went.
        if self.browse.is_narrowed() && batch.added_ids.iter().any(|id| !self.order.contains(id)) {
            parts.push("some are hidden by the current filter".into());
        }
        if parts.is_empty() {
            parts.push("Nothing to add".into());
        }
        self.say(parts.join(" · "), undo, cx);
    }

    pub(crate) fn pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(destination) = self.browse.destination() else {
            return self.say("Items cannot be added to Trash", false, cx);
        };
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Add".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let _ = this.update_in(cx, |this, window, cx| this.import_paths(paths, destination, window, cx));
        })
        .detach();
    }

    /// Ctrl+V: copied files, or a copied picture such as a screenshot.
    pub(crate) fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(clipboard) = cx.read_from_clipboard() else {
            return self.say("The clipboard is empty", false, cx);
        };
        let mut paths = Vec::new();
        for entry in clipboard.entries() {
            match entry {
                ClipboardEntry::ExternalPaths(files) => paths.extend(files.paths().iter().cloned()),
                ClipboardEntry::Image(image) => {
                    let extension = match image.format {
                        ImageFormat::Png => "png",
                        ImageFormat::Jpeg => "jpg",
                        ImageFormat::Webp => "webp",
                        ImageFormat::Gif => "gif",
                        ImageFormat::Svg => "svg",
                        _ => "png",
                    };
                    let directory = self.app.paths().exports().join("pasted");
                    let stamp = hyve_ui::format::date(hyve_core::now_millis()).replace([':', ','], ".");
                    let path = directory.join(format!("Pasted {stamp}.{extension}"));
                    let written =
                        std::fs::create_dir_all(&directory).and_then(|()| std::fs::write(&path, &image.bytes));
                    match written {
                        Ok(()) => paths.push(path),
                        Err(error) => return self.failed(&error.into(), cx),
                    }
                }
                ClipboardEntry::String(_) => {}
            }
        }
        if paths.is_empty() {
            self.say("There is no picture or file to paste", false, cx);
        } else {
            self.import_here(paths, window, cx);
        }
    }

    /// Takes files dropped anywhere in the content area. It lies under everything else there,
    /// so a part with its own drop, such as the search box, comes first.
    pub(crate) fn render_drop_catcher(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("drop-catcher")
            .absolute()
            .inset_0()
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                cx.stop_propagation();
                this.import_here(paths.paths().to_vec(), window, cx);
            }))
            .into_any_element()
    }

    /// The highlight over the content area, shown only while files are dragged over it.
    pub(crate) fn render_drop_overlay(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = Tokens::get(cx);
        let (text, name): (SharedString, &str) = match self.browse.destination() {
            Ok(destination) => (format!("Add to {}", self.destination_name(destination)).into(), "plus"),
            Err(_) => ("Items cannot be added to Trash".into(), "x"),
        };
        div()
            .id("drop-zone")
            .child(wake_pointer())
            .absolute()
            .inset_0()
            .opacity(0.0)
            .drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(1.0))
            .p(px(8.0))
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(tokens.panel_radius)
                    .border_2()
                    .border_color(tokens.accent)
                    .bg(tokens.accent_soft)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .px(px(16.0))
                            .py(px(10.0))
                            .rounded(tokens.panel_radius)
                            .bg(tokens.popover)
                            .shadow_lg()
                            .text_size(px(hyve_ui::size::TEXT))
                            .child(icon(name, 16.0))
                            .child(text),
                    ),
            )
            .test_support()
            .into_any_element()
    }
}
