use std::hash::Hash;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::{core::Handle, object::Id};

/// Utilizado para armazenar assets em cache
#[derive(Debug)]
pub struct SharedCache<K: Eq + Hash + Clone, V> {
    values: FxHashMap<usize, V>,
    key_to_id: FxHashMap<K, usize>,
    id_to_key: FxHashMap<usize, K>,
    owners: FxHashMap<usize, FxHashSet<Id>>,
    next_id: usize,

    owner_values: FxHashMap<Id, FxHashSet<usize>>,
}

impl<K: Eq + Hash + Clone, V> SharedCache<K, V> {
    pub fn new() -> Self {
        Self {
            values: FxHashMap::default(),
            key_to_id: FxHashMap::default(),
            next_id: 0,
            owners: FxHashMap::default(),
            id_to_key: FxHashMap::default(),
            owner_values: FxHashMap::default(),
        }
    }
    fn current_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
    pub fn get_id(&self, key: &K) -> Option<usize> {
        self.key_to_id.get(key).copied()
    }
    pub fn get(&self, id: Handle<V>) -> Option<&V> {
        self.values.get(&id.id)
    }
    pub fn get_mut(&mut self, id: Handle<V>) -> Option<&mut V> {
        self.values.get_mut(&id.id)
    }
    pub fn insert(&mut self, game_object_id: Id, key: K, value: V) -> Handle<V> {
        if let Some(asset_id) = self.key_to_id.get(&key).copied() {
            self.owners
                .entry(asset_id)
                .or_default()
                .insert(game_object_id);

            self.owner_values
                .entry(game_object_id)
                .or_default()
                .insert(asset_id);
            return Handle::new(asset_id);
        }
        let asset_id = self.current_id();

        self.values.insert(asset_id, value);
        self.key_to_id.insert(key.clone(), asset_id);
        self.id_to_key.insert(asset_id, key);

        self.owners
            .entry(asset_id)
            .or_default()
            .insert(game_object_id);

        self.owner_values
            .entry(game_object_id)
            .or_default()
            .insert(asset_id);
        Handle::new(asset_id)
    }
    pub fn clear(&mut self) {
        self.values.clear();
        self.key_to_id.clear();
        self.owner_values.clear();
        self.owners.clear();
        self.id_to_key.clear();
    }
    pub fn remove(&mut self, game_object_id: Id, asset_id: Handle<V>) {
        let id = asset_id.id;

        let mut object_empty = false;
        if let Some(assets) = self.owner_values.get_mut(&game_object_id) {
            assets.remove(&id);
            object_empty = assets.is_empty();
        }
        if object_empty {
            self.owner_values.remove(&game_object_id);
        }

        let should_remove = if let Some(users) = self.owners.get_mut(&id) {
            users.remove(&game_object_id);
            users.is_empty()
        } else {
            false
        };

        if should_remove {
            self.owners.remove(&id);
            self.values.remove(&id);
            if let Some(path) = self.id_to_key.remove(&id) {
                self.key_to_id.remove(&path);
            }
        }
    }
    pub fn remove_owner(&mut self, game_object: Id) {
        if let Some(assets) = self.owner_values.remove(&game_object) {
            for asset_id in assets {
                let should_remove = if let Some(users) = self.owners.get_mut(&asset_id) {
                    users.remove(&game_object);
                    users.is_empty()
                } else {
                    false
                };

                if should_remove {
                    self.owners.remove(&asset_id);
                    self.values.remove(&asset_id);
                    if let Some(path) = self.id_to_key.remove(&asset_id) {
                        self.key_to_id.remove(&path);
                    }
                }
            }
        }
    }
}

impl<K: Eq + Hash + Clone, V> Default for SharedCache<K, V> {
    fn default() -> Self {
        Self::new()
    }
}
