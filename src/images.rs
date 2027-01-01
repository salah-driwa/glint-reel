//! A picture cache with a limit. GPUI keeps every picture it ever decoded, so a long scroll
//! through thumbnails would only ever grow; this one lets the longest unseen go.

use std::collections::HashMap;

use gpui::{
    AnyElement, App, AppContext as _, Entity, ImageCache, ImageCacheError, ImageCacheItem, IntoElement,
    ParentElement as _, RenderImage, Resource, Styled as _, Window, hash, image_cache,
};
use std::sync::Arc;

/// Pictures held at once. A screen shows a few dozen at most.
const LIMIT: usize = 180;

pub struct Pictures {
    items: HashMap<u64, (ImageCacheItem, u64)>,
    uses: u64,
}

impl Pictures {
    pub fn new(cx: &mut App) -> Entity<Pictures> {
        cx.new(|_| Pictures {
            items: HashMap::new(),
            uses: 0,
        })
    }
}

impl ImageCache for Pictures {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        self.uses += 1;
        let key = hash(resource);
        if !self.items.contains_key(&key) {
            while self.items.len() >= LIMIT {
                let Some(oldest) = self
                    .items
                    .iter()
                    .min_by_key(|(_, (_, used))| *used)
                    .map(|(k, _)| *k)
                else {
                    break;
                };
                if let Some((item, _)) = self.items.remove(&oldest)
                    && let Some(Ok(image)) = item.get()
                {
                    cx.drop_image(image, Some(window));
                }
            }
            self.items
                .insert(key, (ImageCacheItem::new(resource, cx), self.uses));
        }
        let (item, used) = self.items.get_mut(&key)?;
        *used = self.uses;
        item.use_image(window)
    }
}

/// `child` with its pictures kept in `cache`. Lists lay their rows out apart from their parents,
/// so every row needs this around it.
pub fn cached(cache: &Entity<Pictures>, child: impl IntoElement) -> AnyElement {
    image_cache(cache.clone())
        .w_full()
        .child(child)
        .into_any_element()
}
