use std::collections::HashMap;

use eframe::egui::ahash;

/// Very simple cache. Currently only used to cache waveform block calculation
#[derive(Debug, Clone)]
pub struct Cache<K, V>
where
    K: std::cmp::Eq + std::hash::Hash + std::borrow::ToOwned<Owned = K>,
{
    cache: HashMap<K, V>,
    metadata_hash: Option<u64>,
}

impl<K, V> Cache<K, V>
where
    K: std::cmp::Eq + std::hash::Hash + std::borrow::ToOwned<Owned = K>,
{
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            metadata_hash: None,
        }
    }

    pub fn lookup_or_insert(
        &mut self,
        key: &K,
        metadata: impl std::hash::Hash,
        or_insert_with: impl FnOnce() -> V,
    ) -> &V {
        use std::hash::{BuildHasher as _, Hasher as _};
        let mut hasher = ahash::RandomState::with_seeds(1, 2, 3, 4).build_hasher();
        metadata.hash(&mut hasher);
        let metadata_hash = hasher.finish();
        if let Some(self_metadata_hash) = &self.metadata_hash
            && *self_metadata_hash == metadata_hash
        {
            return self
                .cache
                .entry(key.to_owned())
                .or_insert_with(or_insert_with);
        }
        println!("cache miss");
        self.metadata_hash = Some(metadata_hash);
        self.cache.clear();
        self.cache
            .entry(key.to_owned())
            .or_insert_with(or_insert_with)
    }
}
