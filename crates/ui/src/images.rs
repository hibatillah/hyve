//! Decoded pictures kept on the GPU, with a byte budget. GPUI's own cache never lets go,
//! so Hyve keeps this one and frees the least recently drawn.

use std::{
    collections::{HashMap, HashSet},
    hash::Hash,
    sync::Arc,
};

use gpui_kit::{App, RenderImage, Window};

/// Turns straight-alpha RGBA into the BGRA image GPUI draws.
pub fn render_image(width: u32, height: u32, mut rgba: Vec<u8>) -> Option<Arc<RenderImage>> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    bgra_image(width, height, rgba)
}

/// For pixels already in GPUI's order, such as video frames.
pub fn bgra_image(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

struct Entry {
    image: Arc<RenderImage>,
    bytes: usize,
    used: u64,
}

pub struct ImageStore<K> {
    entries: HashMap<K, Entry>,
    loading: HashSet<K>,
    failed: HashSet<K>,
    bytes: usize,
    budget: usize,
    clock: u64,
}

impl<K: Clone + Eq + Hash> ImageStore<K> {
    pub fn new(budget_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            loading: HashSet::new(),
            failed: HashSet::new(),
            bytes: 0,
            budget: budget_bytes,
            clock: 0,
        }
    }

    /// Marks the start of a new screenful; images drawn since are safe from eviction.
    pub fn next_frame(&mut self) {
        self.clock += 1;
    }

    pub fn get(&mut self, key: &K) -> Option<Arc<RenderImage>> {
        let clock = self.clock;
        self.entries.get_mut(key).map(|entry| {
            entry.used = clock;
            entry.image.clone()
        })
    }

    /// True when the caller should load `key` now; false when it is present, loading, or broken.
    pub fn claim(&mut self, key: &K) -> bool {
        !self.entries.contains_key(key) && !self.failed.contains(key) && self.loading.insert(key.clone())
    }

    pub fn loading(&self) -> usize {
        self.loading.len()
    }

    pub fn has_failed(&self, key: &K) -> bool {
        self.failed.contains(key)
    }

    /// Stores a finished load; `None` remembers the failure so it is not retried every frame.
    pub fn finish(&mut self, key: K, image: Option<Arc<RenderImage>>) {
        self.loading.remove(&key);
        let Some(image) = image else {
            self.failed.insert(key);
            return;
        };
        let size = image.size(0);
        let bytes = size.width.0.max(0) as usize * size.height.0.max(0) as usize * 4 * image.frame_count();
        self.bytes += bytes;
        if let Some(old) = self.entries.insert(key, Entry { image, bytes, used: self.clock }) {
            self.bytes -= old.bytes;
        }
    }

    pub fn forget_failures(&mut self) {
        self.failed.clear();
    }

    /// Takes out the least recently drawn images until the budget holds.
    pub fn take_excess(&mut self) -> Vec<Arc<RenderImage>> {
        if self.bytes <= self.budget {
            return Vec::new();
        }
        let mut oldest: Vec<(u64, K)> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.used + 1 < self.clock)
            .map(|(key, entry)| (entry.used, key.clone()))
            .collect();
        oldest.sort_by_key(|(used, _)| *used);
        let mut removed = Vec::new();
        for (_, key) in oldest {
            if self.bytes <= self.budget {
                break;
            }
            if let Some(entry) = self.entries.remove(&key) {
                self.bytes -= entry.bytes;
                removed.push(entry.image);
            }
        }
        removed
    }

    /// Frees GPU memory held by evicted images.
    pub fn evict(&mut self, window: &mut Window, _cx: &mut App) {
        for image in self.take_excess() {
            let _ = window.drop_image(image);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(side: u32) -> Option<Arc<RenderImage>> {
        render_image(side, side, vec![0; (side * side * 4) as usize])
    }

    #[test]
    fn channels_are_swapped_for_gpui() {
        let image = render_image(1, 1, vec![1, 2, 3, 4]).unwrap();
        assert_eq!(image.as_bytes(0).unwrap(), [3, 2, 1, 4]);
    }

    #[test]
    fn the_oldest_images_leave_first_and_recent_ones_stay() {
        let mut store = ImageStore::new(3 * 400);
        for key in 0..3 {
            assert!(store.claim(&key));
            assert!(!store.claim(&key));
            store.finish(key, picture(10));
        }
        assert!(store.take_excess().is_empty());
        for _ in 0..3 {
            store.next_frame();
            store.get(&1);
            store.get(&2);
        }
        assert!(store.claim(&3));
        store.finish(3, picture(10));
        assert_eq!(store.take_excess().len(), 1);
        assert!(store.get(&0).is_none() && store.get(&1).is_some());
        assert!(store.claim(&4));
        store.finish(4, None);
        assert!(store.has_failed(&4) && !store.claim(&4));
    }
}
