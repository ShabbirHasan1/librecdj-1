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

    pub fn validate_cache<'a>(
        &'a mut self,
        metadata: impl std::hash::Hash,
    ) -> ValidatedCache<'a, K, V> {
        self._cache_validation(metadata);
        ValidatedCache { cache: self }
    }

    pub fn lookup_or_insert(
        &mut self,
        key: &K,
        metadata: impl std::hash::Hash,
        or_insert_with: impl FnOnce() -> V,
    ) -> &V {
        self._cache_validation(metadata);
        self._lookup_or_insert_without_cache_validation(key, or_insert_with)
    }

    pub fn _cache_validation(&mut self, metadata: impl std::hash::Hash) -> bool {
        use std::hash::{BuildHasher as _, Hasher as _};
        let mut hasher = ahash::RandomState::with_seeds(1, 2, 3, 4).build_hasher();
        metadata.hash(&mut hasher);
        let metadata_hash = hasher.finish();
        if let Some(self_metadata_hash) = &self.metadata_hash
            && *self_metadata_hash == metadata_hash
        {
            return true;
        }
        println!("cache miss");
        self.metadata_hash = Some(metadata_hash);
        self.cache.clear();
        return false;
    }

    pub fn _lookup_or_insert_without_cache_validation(
        &mut self,
        key: &K,
        or_insert_with: impl FnOnce() -> V,
    ) -> &V {
        return self
            .cache
            .entry(key.to_owned())
            .or_insert_with(or_insert_with);
    }
}

#[derive(Debug)]
pub struct ValidatedCache<'a, K, V>
where
    K: std::cmp::Eq + std::hash::Hash + std::borrow::ToOwned<Owned = K>,
{
    cache: &'a mut Cache<K, V>,
}

impl<'a, K, V> ValidatedCache<'a, K, V>
where
    K: std::cmp::Eq + std::hash::Hash + std::borrow::ToOwned<Owned = K>,
{
    pub fn lookup_or_insert(&mut self, key: &K, or_insert_with: impl FnOnce() -> V) -> &V {
        return self
            .cache
            ._lookup_or_insert_without_cache_validation(key, or_insert_with);
    }
}
