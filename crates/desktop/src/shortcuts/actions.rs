//! Every command, in one place. Keys, menus, and buttons all come through `run`.

use std::path::PathBuf;

use gpui_kit::AppContext as _;
use gpui_kit::{ClipboardItem, Context, PathPromptOptions, Window, point, px};
use hyve_core::{
    ItemId, View,
    settings::{DoubleClick, SIZE_DEFAULT, SIZE_STEP, ViewMode},
    shortcuts::Command,
};

use crate::{Hyve, inspector::Editable, search::browse::Page, settings::SettingsPage, shortcuts::keys::movement};

fn count(number: usize, what: &str) -> String {
    format!("{number} {what}{}", if number == 1 { "" } else { "s" })
}

impl Hyve {
    pub fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        use Command::*;
        let ids = self.selected();
        let cursor = self.selection.cursor().or_else(|| ids.first().copied());
        let trash = self.browse.view() == Some(View::Trash);
        match command {
            ViewGrid => self.set_view_mode(ViewMode::Grid, cx),
            ViewMasonry => self.set_view_mode(ViewMode::Masonry, cx),
            ViewList => self.set_view_mode(ViewMode::List, cx),
            Larger => self.set_size(self.app.settings().size + SIZE_STEP, cx),
            Smaller => self.set_size(self.app.settings().size - SIZE_STEP, cx),
            DefaultSize => self.set_size(SIZE_DEFAULT, cx),
            ViewMenu => self.toggle_view_menu(window, cx),
            LeftSidebar => {
                self.save(cx, |settings| settings.left_sidebar_visible = !settings.left_sidebar_visible);
                cx.notify();
            }
            RightSidebar => {
                self.save(cx, |settings| settings.right_sidebar_visible = !settings.right_sidebar_visible);
                self.inspector.invalidate();
                cx.notify();
            }
            BothSidebars => {
                let settings = self.app.settings();
                let show = !settings.left_sidebar_visible && !settings.right_sidebar_visible;
                self.save(cx, |settings| {
                    settings.left_sidebar_visible = show;
                    settings.right_sidebar_visible = show;
                });
                self.inspector.invalidate();
                cx.notify();
            }
            FullScreen => {
                self.pointer_at_top = false;
                window.toggle_fullscreen();
            }
            GoInbox => self.go(Page::Items(View::Inbox), cx),
            GoAll => self.go(Page::Items(View::All), cx),
            GoFolders => self.go(Page::Folders, cx),
            GoTrash => self.go(Page::Items(View::Trash), cx),
            Back => {
                if self.browse.back() {
                    self.arrived(cx);
                }
            }
            Forward => {
                if self.browse.forward() {
                    self.arrived(cx);
                }
            }
            MoveLeft | MoveRight | MoveUp | MoveDown | MoveFirst | MoveLast => {
                if let Some((direction, to_end)) = movement(command) {
                    self.move_selection(direction, to_end, false, cx);
                }
            }
            Search => {
                self.preview = None;
                self.search.update(cx, |search, cx| {
                    search.focus(window, cx);
                    search.select_all(window, cx);
                });
            }
            OpenFilters => {
                self.filter_bar = !self.filter_bar;
                cx.notify();
            }
            ClearFilters => self.clear_filters(window, cx),
            SelectAll => {
                self.selection.all(&self.order);
                self.inspector.invalidate();
                cx.notify();
            }
            Cancel => self.cancel(window, cx),
            Preview => {
                if self.preview.is_some() {
                    self.close_preview(window, cx);
                } else if let Some(id) = cursor {
                    self.open_preview(id, window, cx);
                }
            }
            Open => {
                if let Some(id) = cursor {
                    self.open_item(id, window, cx);
                }
            }
            ShowInExplorer => {
                if let Some(id) = cursor {
                    self.show_in_explorer(id, cx);
                }
            }
            OpenWithDefaultApp => {
                if let Some(id) = cursor {
                    self.open_external(id, cx);
                }
            }
            Rename => {
                if let Some(id) = cursor
                    && !trash
                    && (ids.len() > 1 || !self.edit_field(Editable::Name, window, cx))
                {
                    self.ask_rename_item(id, window, cx);
                }
            }
            AddTag => {
                if !ids.is_empty() && !trash && !self.edit_field(Editable::Tag, window, cx) {
                    self.ask_tag(ids, window, cx);
                }
            }
            AddToFolder => {
                if !ids.is_empty() && !trash {
                    let entries = self.folder_entries(ids);
                    let size = window.viewport_size();
                    self.open_menu(point(size.width / 2.0 - px(116.0), size.height / 3.0), entries, cx);
                }
            }
            WriteNote => {
                if !trash && ids.len() == 1 && !self.edit_field(Editable::Note, window, cx) {
                    self.say("Widen the window to write a note", false, cx);
                }
            }
            Copy => self.copy_items(ids, cx),
            Paste => self.paste(window, cx),
            CopyLink => {
                let link =
                    cursor.and_then(|id| self.app.item(id)).map(|item| item.link.clone()).filter(|l| !l.is_empty());
                match link {
                    Some(link) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(link));
                        self.say("Link copied", false, cx);
                    }
                    None => self.say("That item has no link", false, cx),
                }
            }
            RotateRight | RotateLeft => {
                if !ids.is_empty() && !trash {
                    let result = self.app.rotate(&ids, if command == RotateRight { 1 } else { -1 });
                    self.apply(result, cx);
                }
            }
            FlipHorizontal | FlipVertical => {
                if !ids.is_empty() && !trash {
                    let result = self.app.flip(&ids, command == FlipHorizontal);
                    self.apply(result, cx);
                }
            }
            Export => self.export(ids, cx),
            MoveToTrash => {
                if !ids.is_empty() && !trash {
                    let next = self.neighbor_after_removal(&ids);
                    let result = self.app.trash(&ids);
                    self.apply(result, cx);
                    self.after_removal(next, window, cx);
                }
            }
            PutBack => {
                if !ids.is_empty() && trash {
                    let result = self.app.put_back(&ids);
                    self.apply(result, cx);
                }
            }
            DeleteForever => {
                if !ids.is_empty() && trash {
                    self.ask_delete_forever(ids, window, cx);
                }
            }
            AddFiles => self.pick_files(window, cx),
            NewFolder => self.ask_new_folder(None, Vec::new(), window, cx),
            PreviousItem => self.preview_step(-1, window, cx),
            NextItem => self.preview_step(1, window, cx),
            ZoomIn => self.preview_zoom(1.25, window, cx),
            ZoomOut => self.preview_zoom(0.8, window, cx),
            FitScreen => self.preview_fit(cx),
            ActualSize => self.preview_actual_size(window, cx),
            PlayPause => self.video_toggle(cx),
            Mute => self.video_mute(cx),
            SeekBack => self.video_skip(-5.0, cx),
            SeekForward => self.video_skip(5.0, cx),
            Undo | Redo => {
                let result = if command == Undo { self.app.undo() } else { self.app.redo() };
                match result {
                    Ok(Some(label)) => {
                        let verb = if command == Undo { "Undid" } else { "Redid" };
                        self.say(format!("{verb}: {label}"), false, cx);
                    }
                    Ok(None) => {
                        self.say(if command == Undo { "Nothing to undo" } else { "Nothing to redo" }, false, cx)
                    }
                    Err(error) => self.failed(&error, cx),
                }
                self.changed(cx);
            }
            OpenSettings => self.open_settings(SettingsPage::General, window, cx),
            ShortcutList => self.show_shortcuts(cx),
            CloseWindow => self.close_window(window, cx),
        }
    }

    /// Escape closes the innermost thing that is open.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.cancel_drag(window, cx) || self.close_menu(cx) {
            return;
        }
        if self.view_menu.take().is_some() || self.dialog.take().is_some() || self.settings_panel.take().is_some() {
            window.focus(&self.focus, cx);
        } else if self.preview.is_some() {
            self.close_preview(window, cx);
        } else if !self.selection.is_empty() {
            self.selection.clear();
            self.inspector.invalidate();
        } else if self.browse.is_narrowed() {
            self.clear_filters(window, cx);
        } else {
            self.filter_bar = false;
        }
        cx.notify();
    }

    fn set_view_mode(&mut self, mode: ViewMode, cx: &mut Context<Self>) {
        self.save(cx, |settings| settings.view_mode = mode);
        cx.notify();
    }

    fn set_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.save(cx, |settings| settings.size = size);
        cx.notify();
    }

    /// The item that takes the place of removed ones.
    fn neighbor_after_removal(&self, removed: &[ItemId]) -> Option<ItemId> {
        let last = self.order.iter().rposition(|id| removed.contains(id))?;
        self.order[last + 1..].iter().chain(self.order[..last].iter().rev()).find(|id| !removed.contains(id)).copied()
    }

    /// Keeps the keyboard flow going after items disappear.
    fn after_removal(&mut self, next: Option<ItemId>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(next) = next.filter(|id| self.order.contains(id)) else {
            if self.preview.is_some() {
                self.close_preview(window, cx);
            }
            return;
        };
        self.selection.only(next);
        self.inspector.invalidate();
        if self.preview.is_some() {
            self.preview_show(next, window, cx);
        }
    }

    pub(crate) fn open_item(&mut self, id: ItemId, window: &mut Window, cx: &mut Context<Self>) {
        match self.app.settings().double_click {
            DoubleClick::Preview => self.open_preview(id, window, cx),
            DoubleClick::DefaultApp => self.open_external(id, cx),
        }
    }

    pub(crate) fn mark_opened(&mut self, id: ItemId) {
        if let Err(error) = self.app.mark_opened(id, hyve_core::now_millis()) {
            log::error!(target: "hyve", "could not note the opening: {error:#}");
        }
        self.refresh_stats();
    }

    fn show_in_explorer(&mut self, id: ItemId, cx: &mut Context<Self>) {
        let job = match self.app.readable_copy_job(id) {
            Ok(job) => job,
            Err(error) => return self.failed(&error, cx),
        };
        let task = cx.background_spawn(async move { hyve_platform::shell::show_in_explorer(&job()?) });
        cx.spawn(async move |this, cx| {
            if let Err(error) = task.await {
                let _ = this.update(cx, |this, cx| this.failed(&error, cx));
            }
        })
        .detach();
    }

    pub(crate) fn open_external(&mut self, id: ItemId, cx: &mut Context<Self>) {
        let job = match self.app.readable_copy_job(id) {
            Ok(job) => job,
            Err(error) => return self.failed(&error, cx),
        };
        self.mark_opened(id);
        let task = cx.background_spawn(async move { hyve_platform::shell::open_file(&job()?) });
        cx.spawn(async move |this, cx| {
            if let Err(error) = task.await {
                let _ = this.update(cx, |this, cx| this.failed(&error, cx));
            }
        })
        .detach();
    }

    pub(crate) fn open_link(&mut self, id: ItemId, cx: &mut Context<Self>) {
        let Some(link) = self.app.item(id).map(|item| item.link.clone()) else { return };
        if let Err(error) = hyve_platform::shell::open_link(&link) {
            self.failed(&error, cx);
        }
    }

    fn copy_items(&mut self, ids: Vec<ItemId>, cx: &mut Context<Self>) {
        if ids.is_empty() {
            return;
        }
        let jobs: anyhow::Result<Vec<_>> = ids.iter().map(|id| self.app.readable_copy_job(*id)).collect();
        let jobs = match jobs {
            Ok(jobs) => jobs,
            Err(error) => return self.failed(&error, cx),
        };
        let task =
            cx.background_spawn(
                async move { jobs.into_iter().map(|job| job()).collect::<anyhow::Result<Vec<PathBuf>>>() },
            );
        cx.spawn(async move |this, cx| {
            let paths = task.await;
            let _ = this.update(cx, |this, cx| {
                match paths.and_then(|paths| hyve_platform::clipboard::copy_files(&paths)) {
                    Ok(()) => this.say(format!("Copied {}", count(ids.len(), "file")), false, cx),
                    Err(error) => this.failed(&error, cx),
                }
            });
        })
        .detach();
    }

    fn export(&mut self, ids: Vec<ItemId>, cx: &mut Context<Self>) {
        let downloads =
            std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Downloads")).unwrap_or_default();
        match ids.as_slice() {
            [] => {}
            [id] => {
                let Some(item) = self.app.item(*id) else { return };
                let name = format!("{}.{}", hyve_core::filename::sanitize(&item.name), item.kind.extension());
                let chosen = cx.prompt_for_new_path(&downloads, Some(&name));
                let id = *id;
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(path))) = chosen.await else { return };
                    let _ = this.update(cx, |this, cx| this.export_to(vec![(id, path)], cx));
                })
                .detach();
            }
            _ => {
                let chosen = cx.prompt_for_paths(PathPromptOptions {
                    files: false,
                    directories: true,
                    multiple: false,
                    prompt: Some("Export here".into()),
                });
                cx.spawn(async move |this, cx| {
                    let Ok(Ok(Some(folders))) = chosen.await else { return };
                    let Some(folder) = folders.into_iter().next() else { return };
                    let _ = this.update(cx, |this, cx| {
                        let taken = std::cell::RefCell::new(std::collections::HashSet::new());
                        let targets = ids
                            .iter()
                            .filter_map(|id| this.app.item(*id))
                            .map(|item| {
                                let name =
                                    hyve_core::filename::unique_file_name(&item.name, item.kind.extension(), |file| {
                                        folder.join(file).exists() || taken.borrow().contains(&file.to_lowercase())
                                    });
                                taken.borrow_mut().insert(name.to_lowercase());
                                (item.id, folder.join(name))
                            })
                            .collect();
                        this.export_to(targets, cx);
                    });
                })
                .detach();
            }
        }
    }

    pub(crate) fn export_to(&mut self, targets: Vec<(ItemId, PathBuf)>, cx: &mut Context<Self>) {
        let jobs: anyhow::Result<Vec<_>> = targets.iter().map(|(id, path)| self.app.export_job(*id, path)).collect();
        let jobs = match jobs {
            Ok(jobs) => jobs,
            Err(error) => return self.failed(&error, cx),
        };
        let number = jobs.len();
        let task = cx.background_spawn(async move { jobs.into_iter().try_for_each(|job| job().map(drop)) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(()) => this.say(format!("Exported {}", count(number, "file")), false, cx),
                Err(error) => this.failed(&error, cx),
            });
        })
        .detach();
    }
}
