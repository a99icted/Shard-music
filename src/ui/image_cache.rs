use super::*;
use std::collections::HashMap;

struct Entry {
    item: ImageCacheItem,
    used: u64,
}

/// Bound decoded images and explicitly release their GPU atlas tiles on eviction.
pub(super) struct ArtworkCache {
    entries: HashMap<Resource, Entry>,
    frame: u64,
    weak: WeakEntity<Self>,
    maintenance_pending: bool,
}

impl ArtworkCache {
    #[allow(dead_code)]
    pub(super) fn diagnostics(&mut self) -> (usize, usize) {
        let bytes = self
            .entries
            .values_mut()
            .filter_map(|entry| entry.item.get())
            .filter_map(Result::ok)
            .map(|image| {
                (0..image.frame_count())
                    .filter_map(|i| image.as_bytes(i))
                    .map(<[u8]>::len)
                    .sum::<usize>()
            })
            .sum();
        (self.entries.len(), bytes)
    }
    pub fn new(cx: &mut App) -> Entity<Self> {
        let entity = cx.new(|cx| Self {
            entries: HashMap::new(),
            frame: 0,
            weak: cx.weak_entity(),
            maintenance_pending: false,
        });
        cx.observe_release(&entity, |cache, cx| {
            for (_, mut entry) in cache.entries.drain() {
                if let Some(Ok(image)) = entry.item.get() {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();
        entity
    }

    pub fn begin_frame(&mut self, window: &mut Window, cx: &mut App) {
        let mut bytes: usize = self
            .entries
            .values_mut()
            .filter_map(|e| e.item.get())
            .filter_map(Result::ok)
            .map(|image| {
                (0..image.frame_count())
                    .filter_map(|i| image.as_bytes(i))
                    .map(<[u8]>::len)
                    .sum::<usize>()
            })
            .sum();
        let mut evicted = false;
        while self.entries.len() > 96 || bytes > 32 * 1024 * 1024 {
            let Some(key) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.used)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            let mut entry = self.entries.remove(&key).unwrap();
            evicted = true;
            if let Some(Ok(image)) = entry.item.get() {
                bytes = bytes.saturating_sub(
                    (0..image.frame_count())
                        .filter_map(|i| image.as_bytes(i))
                        .map(<[u8]>::len)
                        .sum::<usize>(),
                );
                cx.drop_image(image, Some(window));
            }
        }
        if evicted {
            // Cached views retain atlas tile IDs. Repaint them after releasing
            // tiles so they cannot replay references to an evicted image.
            window.refresh();
        }
    }

    fn schedule_maintenance(&mut self, window: &mut Window) {
        if self.maintenance_pending {
            return;
        }
        self.maintenance_pending = true;
        let weak = self.weak.clone();
        // Image loads happen in child views, even while MusicApp stays cached.
        // Enforce limits before the next paint, outside the current scene build.
        window.on_next_frame(move |window, cx| {
            let _ = weak.update(cx, |cache, cx| {
                cache.maintenance_pending = false;
                cache.begin_frame(window, cx);
            });
        });
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut App) {
        for (_, mut entry) in self.entries.drain() {
            if let Some(Ok(image)) = entry.item.get() {
                cx.drop_image(image, Some(window));
            }
        }
    }

    pub fn remove_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut App) {
        if let Some(mut entry) = self.entries.remove(&Resource::from(path))
            && let Some(Ok(image)) = entry.item.get()
        {
            cx.drop_image(image, Some(window));
        }
    }
}

impl ImageCache for ArtworkCache {
    fn load(
        &mut self,
        source: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        // Track actual image accesses, not parent renders. Child list scrolling
        // must update recency as well as enforce the shared cache limits.
        self.frame = self.frame.wrapping_add(1);
        if let Some(entry) = self.entries.get_mut(source) {
            entry.used = self.frame;
            return entry.item.get();
        }
        use futures::FutureExt;
        let future = AssetLogger::<ImageAssetLoader>::load(source.clone(), cx);
        let task = cx.background_executor().spawn(future).shared();
        self.entries.insert(
            source.clone(),
            Entry {
                item: ImageCacheItem::Loading(task.clone()),
                used: self.frame,
            },
        );
        self.schedule_maintenance(window);
        let entity = window.current_view();
        let weak = self.weak.clone();
        window
            .spawn(cx, async move |cx| {
                let _ = task.await;
                cx.on_next_frame(move |window, cx| {
                    // Decoded byte size becomes known only after loading.
                    let _ = weak.update(cx, |cache, cx| cache.begin_frame(window, cx));
                    cx.notify(entity);
                });
            })
            .detach();
        None
    }
}
