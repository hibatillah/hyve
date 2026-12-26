//! Loading thumbnails off the main thread into the GPU image store.

use std::{collections::HashMap, sync::Arc};

use gpui_kit::AppContext as _;
use gpui_kit::{Context, RenderImage, Window};
use hyve_core::{ItemId, Orientation};
use hyve_ui::{ImageStore, render_image};

use crate::Hyve;

/// GPU memory for thumbnails; the least recently drawn leave first.
const BUDGET_BYTES: usize = 384 * 1024 * 1024;
const LOADS_AT_ONCE: usize = 8;

type Key = (ItemId, Orientation);

pub(crate) struct Thumbnails {
    store: ImageStore<Key>,
    /// What was last drawn for an item, kept on screen while a turned version loads.
    last: HashMap<ItemId, Key>,
}

impl Thumbnails {
    pub fn new() -> Self {
        Self { store: ImageStore::new(BUDGET_BYTES), last: HashMap::new() }
    }

    pub fn next_frame(&mut self) {
        self.store.next_frame();
    }

    pub fn evict(&mut self, window: &mut Window, cx: &mut gpui_kit::App) {
        self.store.evict(window, cx);
    }

    /// Lets broken or missing files be tried again, such as after R2 is connected.
    pub fn retry_failed(&mut self) {
        self.store.forget_failures();
    }

    /// The picture for an item if it is already loaded, without asking for it.
    pub fn loaded(&mut self, id: ItemId) -> Option<Arc<RenderImage>> {
        let key = *self.last.get(&id)?;
        self.store.get(&key)
    }
}

impl Hyve {
    /// The item's thumbnail, starting a load when it is not here yet.
    pub(crate) fn thumbnail(&mut self, id: ItemId, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let item = self.app.item(id)?;
        let key = (id, item.orientation);
        let thumbnails = &mut self.gallery.thumbnails;
        if let Some(image) = thumbnails.store.get(&key) {
            thumbnails.last.insert(id, key);
            return Some(image);
        }
        if thumbnails.store.loading() < LOADS_AT_ONCE && thumbnails.store.claim(&key) {
            let path = self.app.thumbnail_path(item);
            let rebuild = self.app.thumbnail_job(id).ok();
            let orientation = item.orientation;
            let load = cx.background_spawn(async move {
                let bytes = match std::fs::read(&path) {
                    Ok(bytes) => bytes,
                    // Evicted or never made on this device: make it from the original.
                    Err(_) => std::fs::read(rebuild?().ok()?).ok()?,
                };
                let mut picture = hyve_media::Picture::decode_compact(&bytes).ok()?;
                if !orientation.is_identity() {
                    picture = hyve_media::orient(&picture, orientation);
                }
                render_image(picture.width, picture.height, picture.rgba)
            });
            cx.spawn(async move |this, cx| {
                let image = load.await;
                let _ = this.update(cx, |this, cx| {
                    this.gallery.thumbnails.store.finish(key, image);
                    cx.notify();
                });
            })
            .detach();
        }
        self.gallery.thumbnails.loaded(id)
    }
}
