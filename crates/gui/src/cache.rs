use std::collections::HashMap;

/// Very simple cache. Currently only used to cache waveform block calculation
#[derive(Debug, Clone)]
pub struct Cache<K, V, M>
where
    K: std::cmp::Eq + std::hash::Hash + std::borrow::ToOwned<Owned = K>,
    M: std::cmp::PartialEq + std::borrow::ToOwned<Owned = M>,
{
    cache: HashMap<K, V>,
    metadata: Option<M>,
}

impl<K, V, M> Cache<K, V, M>
where
    K: std::cmp::Eq + std::hash::Hash + std::borrow::ToOwned<Owned = K>,
    M: std::cmp::PartialEq + std::borrow::ToOwned<Owned = M>,
{
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            metadata: None,
        }
    }

    pub fn lookup_or_insert(
        &mut self,
        key: &K,
        metadata: &M,
        or_insert_with: impl FnOnce() -> V,
    ) -> &V {
        if let Some(self_metadata) = &self.metadata
            && self_metadata == metadata
        {
            return self
                .cache
                .entry(key.to_owned())
                .or_insert_with(or_insert_with);
        }
        println!("cache miss");
        self.metadata = Some(metadata.to_owned());
        self.cache.clear();
        self.cache.remove(&key);
        self.cache
            .entry(key.to_owned())
            .or_insert_with(or_insert_with)
    }
}
